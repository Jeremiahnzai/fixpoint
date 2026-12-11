import { Component, type ReactNode } from "react";
import { ErrorState } from "../components/ui/EmptyState";

interface State {
  error: Error | null;
}

/** Keeps one broken page from taking down the whole window. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <ErrorState
          message={`This page hit an unexpected error: ${this.state.error.message}`}
          onRetry={() => this.setState({ error: null })}
        />
      );
    }
    return this.props.children;
  }
}
