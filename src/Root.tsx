import App from "./App";
import { AppErrorBoundary } from "./AppErrorBoundary";
import { VaultGate } from "./features/vault/VaultGate";

export function Root() {
  return (
    <AppErrorBoundary>
      <VaultGate>
        <App />
      </VaultGate>
    </AppErrorBoundary>
  );
}
