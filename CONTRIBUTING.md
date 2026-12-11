# Contributing

Thanks for helping. A few rules keep FixPoint small and honest:

1. **Read the hard rules** in the project spec (no telemetry, least privilege, no shell strings, official driver sources only, recovery first, nothing destructive without consent, "fixed" only when verified, no faked parity).
2. **Run the checks** before opening a PR: `pnpm typecheck && pnpm lint && pnpm test`, and for Rust `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
3. **New dependency?** Add one line to `docs/DEPENDENCIES.md` with its size, licence and why it's needed.
4. **Keep files small:** no source file over 400 lines; UI components over 150 lines get split.
5. **Never present mock data as real.** Unavailable readings show `—` with a reason.
6. **Destructive repair tests** run only in a VM, behind `--features vm-tests`.
7. Update `docs/STATUS.md` and `docs/CAPABILITIES.md` when behaviour changes on a platform.
