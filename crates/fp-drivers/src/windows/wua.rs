//! The Windows Update Agent (spec §6.6): driver search (works without administrator
//! rights, used by the app) and download with progress (needs administrator rights, used
//! by the helper). Windows Update checks each file against its signed update data while
//! downloading; FixPoint then checks the package again itself (see `package`).

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::core::{implement, Interface, Ref, BSTR};
use windows::Win32::Foundation::{DECIMAL, VARIANT_TRUE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::UpdateAgent::{
    IDownloadCompletedCallback, IDownloadCompletedCallbackArgs, IDownloadCompletedCallback_Impl, IDownloadJob,
    IDownloadProgressChangedCallback, IDownloadProgressChangedCallbackArgs, IDownloadProgressChangedCallback_Impl,
    IUpdate, IUpdateCollection, IUpdateSession, IWindowsDriverUpdate, UpdateCollection, UpdateSession, orcSucceeded,
    orcSucceededWithErrors,
};
use windows::Win32::System::Variant::VARIANT;

use super::is_network_error;
use crate::version::iso_from_ole;
use crate::{Listed, SourceError};

const APP_ID: &str = "FixPoint";
const POLL: Duration = Duration::from_millis(250);
/// A driver download that takes longer than this is abandoned.
const MAX_DOWNLOAD: Duration = Duration::from_secs(45 * 60);

/// COM for this thread, released on drop when this call initialised it.
struct Com(bool);

impl Com {
    fn init() -> Self {
        // SAFETY: per-thread initialisation; balanced in `drop`.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
    }
}

fn source_error(e: &windows::core::Error, doing: &str) -> SourceError {
    let hr = e.code().0 as u32;
    if is_network_error(hr) {
        SourceError::Unreachable(format!("Windows Update couldn't be reached while {doing} (0x{hr:08X})"))
    } else {
        SourceError::Failed(format!("Windows Update reported an error while {doing} (0x{hr:08X})"))
    }
}

fn decimal(d: &DECIMAL) -> f64 {
    // SAFETY: reading plain integer fields of a fully initialised DECIMAL.
    let (scale, sign, lo) = unsafe { (d.Anonymous1.Anonymous.scale, d.Anonymous1.Anonymous.sign, d.Anonymous2.Lo64) };
    let v = (f64::from(d.Hi32) * 18_446_744_073_709_551_616.0 + lo as f64) / 10f64.powi(i32::from(scale));
    if sign & 0x80 != 0 {
        -v
    } else {
        v
    }
}

fn text(b: windows::core::Result<BSTR>) -> Option<String> {
    b.ok().map(|s| s.to_string().trim().to_owned()).filter(|s| !s.is_empty())
}

fn session() -> windows::core::Result<IUpdateSession> {
    // SAFETY: COM is initialised on this thread by the caller.
    unsafe {
        let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?;
        s.SetClientApplicationID(&BSTR::from(APP_ID))?;
        Ok(s)
    }
}

/// Driver updates Windows Update lists for this PC that aren't installed or hidden.
pub fn search() -> Result<Vec<Listed>, SourceError> {
    let _com = Com::init();
    let run = || -> windows::core::Result<Vec<Listed>> {
        // SAFETY: COM calls on interfaces returned by the agent, on this initialised thread.
        unsafe {
            let searcher = session()?.CreateUpdateSearcher()?;
            let result = searcher.Search(&BSTR::from("IsInstalled=0 and Type='Driver' and IsHidden=0"))?;
            let updates = result.Updates()?;
            let mut out = Vec::new();
            for i in 0..updates.Count()? {
                let u = updates.get_Item(i)?;
                let Ok(d) = u.cast::<IWindowsDriverUpdate>() else { continue };
                let Some(hardware_id) = text(d.DriverHardwareID()) else { continue };
                out.push(Listed {
                    update_id: u.Identity()?.UpdateID()?.to_string(),
                    title: text(u.Title()).unwrap_or_else(|| "Driver update".into()),
                    hardware_id,
                    provider: text(d.DriverProvider()),
                    class: text(d.DriverClass()),
                    date: d.DriverVerDate().ok().and_then(iso_from_ole),
                    size_bytes: u.MaxDownloadSize().ok().map(|m| decimal(&m)).filter(|s| *s > 0.0),
                });
            }
            Ok(out)
        }
    };
    run().map_err(|e| source_error(&e, "searching"))
}

#[implement(IDownloadProgressChangedCallback)]
struct OnProgress {
    _unused: u8,
}

impl IDownloadProgressChangedCallback_Impl for OnProgress_Impl {
    fn Invoke(&self, _job: Ref<IDownloadJob>, _args: Ref<IDownloadProgressChangedCallbackArgs>) -> windows::core::Result<()> {
        Ok(())
    }
}

#[implement(IDownloadCompletedCallback)]
struct OnCompleted {
    _unused: u8,
}

impl IDownloadCompletedCallback_Impl for OnCompleted_Impl {
    fn Invoke(&self, _job: Ref<IDownloadJob>, _args: Ref<IDownloadCompletedCallbackArgs>) -> windows::core::Result<()> {
        Ok(())
    }
}

/// What a finished download hands back.
pub struct Downloaded {
    update: IUpdate,
    pub hardware_id: String,
    pub title: String,
    pub date: Option<String>,
}

impl Downloaded {
    /// Copies the downloaded files, extracted from their cabinet, into `dir`.
    pub fn copy_to(&self, dir: &Path) -> Result<(), String> {
        let path = BSTR::from(dir.to_string_lossy().as_ref());
        // SAFETY: `update` is a downloaded update from this thread's session.
        unsafe { self.update.CopyFromCache(&path, VARIANT_TRUE) }.map_err(|e| format!("The downloaded files couldn't be copied out: {e}"))
    }
}

/// Downloads one driver update by ID, reporting (bytes so far, total when known). The
/// caller must keep this thread's COM alive until it's done with the result, so the work
/// happens inside `then`.
pub fn download<T>(update_id: &str, on_bytes: &mut dyn FnMut(f64, Option<f64>), then: impl FnOnce(&Downloaded) -> T) -> Result<T, SourceError> {
    let _com = Com::init();
    // SAFETY: COM is initialised on this thread above.
    let found = unsafe { find(update_id) }.map_err(|e| source_error(&e, "looking up the update"))?;
    let Some((session, update)) = found else {
        return Err(SourceError::Failed("Windows Update no longer offers this driver".into()));
    };
    // SAFETY: the interfaces come from this thread's session.
    match unsafe { run_download(&session, &update, on_bytes) } {
        Ok(true) => {}
        Ok(false) => return Err(SourceError::Interrupted("Windows Update reported the download as incomplete".into())),
        Err(e) => {
            let hr = e.code().0 as u32;
            return Err(if is_network_error(hr) {
                SourceError::Interrupted(format!("the connection to Windows Update was lost (0x{hr:08X})"))
            } else {
                SourceError::Failed(format!("Windows Update stopped with error 0x{hr:08X}"))
            });
        }
    }
    // SAFETY: plain property reads on the downloaded update.
    let (hardware_id, title, date) = unsafe {
        let d = update.cast::<IWindowsDriverUpdate>().map_err(|_| SourceError::Failed("This update isn't a driver".into()))?;
        (text(d.DriverHardwareID()).unwrap_or_default(), text(update.Title()).unwrap_or_default(), d.DriverVerDate().ok().and_then(iso_from_ole))
    };
    Ok(then(&Downloaded { update, hardware_id, title, date }))
}

/// The update with this ID, if Windows Update still offers it.
///
/// # Safety
/// COM must be initialised on this thread.
unsafe fn find(update_id: &str) -> windows::core::Result<Option<(IUpdateSession, IUpdate)>> {
    // The ID is a validated GUID (fp-model), so it can't change the query's meaning.
    let criteria = BSTR::from(format!("UpdateID='{update_id}'").as_str());
    // SAFETY: the caller's contract.
    unsafe {
        let s = session()?;
        let updates = s.CreateUpdateSearcher()?.Search(&criteria)?.Updates()?;
        Ok(if updates.Count()? == 1 { Some((s, updates.get_Item(0)?)) } else { None })
    }
}

/// # Safety
/// COM must be initialised on this thread; the interfaces come from its session.
unsafe fn run_download(session: &IUpdateSession, update: &IUpdate, on_bytes: &mut dyn FnMut(f64, Option<f64>)) -> windows::core::Result<bool> {
    // SAFETY: the caller's contract.
    unsafe {
        let list: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_ALL)?;
        list.Add(update)?;
        let downloader = session.CreateUpdateDownloader()?;
        downloader.SetClientApplicationID(&BSTR::from(APP_ID))?;
        downloader.SetUpdates(&list)?;
        let progress: IDownloadProgressChangedCallback = OnProgress { _unused: 0 }.into();
        let completed: IDownloadCompletedCallback = OnCompleted { _unused: 0 }.into();
        let job = downloader.BeginDownload(&progress.cast::<windows::core::IUnknown>()?, &completed.cast::<windows::core::IUnknown>()?, &VARIANT::default())?;
        let started = Instant::now();
        loop {
            if let Ok(p) = job.GetProgress() {
                let done = p.CurrentUpdateBytesDownloaded().map(|d| decimal(&d)).unwrap_or(0.0);
                let total = p.CurrentUpdateBytesToDownload().map(|d| decimal(&d)).ok().filter(|t| *t > 0.0);
                on_bytes(done, total);
            }
            if job.IsCompleted()?.0 != 0 {
                break;
            }
            if started.elapsed() > MAX_DOWNLOAD {
                let _ = job.RequestAbort();
            }
            sleep(POLL);
        }
        let result = downloader.EndDownload(&job)?;
        let code = result.ResultCode()?;
        Ok((code == orcSucceeded || code == orcSucceededWithErrors) && update.IsDownloaded()?.0 != 0)
    }
}
