import { Component, type ErrorInfo, type ReactNode } from "react";

interface Props {
  children: ReactNode;
  onReload?: () => void;
}

interface State {
  failed: boolean;
}

export class AppErrorBoundary extends Component<Props, State> {
  state: State = { failed: false };

  static getDerivedStateFromError(): State {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("the window stopped on an error while drawing", error, info.componentStack);
  }

  render() {
    if (this.state.failed) {
      return <CrashScreen onReload={this.props.onReload ?? (() => window.location.reload())} />;
    }
    return this.props.children;
  }
}

export function CrashScreen({ onReload }: { onReload: () => void }) {
  return (
    <main className="empty-state crash-screen" role="alert">
      <h1>Earshot Notes ran into a problem</h1>
      <p>This window stopped working. A recording in progress continues, and your saved meetings are safe.</p>
      <button type="button" className="button primary" onClick={onReload} autoFocus>
        Reload
      </button>
    </main>
  );
}
