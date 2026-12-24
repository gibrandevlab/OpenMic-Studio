import { Mic } from "lucide-react";

function App() {
  return (
    <main className="flex min-h-screen items-center justify-center bg-canvas p-6 text-slate-100">
      <section className="w-full max-w-2xl rounded-2xl border border-white/10 bg-card p-8 shadow-2xl">
        <div className="flex items-center gap-4">
          <span
            className="flex h-11 w-11 items-center justify-center rounded-xl bg-accent/15 text-accent"
            aria-hidden="true"
          >
            <Mic size={22} />
          </span>
          <div>
            <h1 className="text-xl font-semibold tracking-tight">
              OpenMic Studio
            </h1>
            <p className="text-sm text-slate-400">Fondasi proyek siap</p>
          </div>
        </div>

        <p className="mt-6 text-sm leading-6 text-slate-300">
          Scaffold Tauri v2, React, TypeScript, Vite, dan Tailwind sudah
          terpasang. Antarmuka dan pemrosesan audio akan ditambahkan pada sesi
          berikutnya.
        </p>
      </section>
    </main>
  );
}

export default App;
