import type { ReactNode } from "react";

export function VaultScreen({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="vault-screen">
      <section className="vault-card" aria-labelledby="vault-title">
        <h1 id="vault-title">{title}</h1>
        {children}
      </section>
    </main>
  );
}
