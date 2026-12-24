import { useId, type ReactNode } from "react";

interface CardProps {
  title?: string;
  description?: string;
  icon?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}

export function Card({
  title,
  description,
  icon,
  action,
  children,
  className = "",
}: CardProps) {
  const titleId = useId();
  const hasHeader = Boolean(title || description || action);

  return (
    <section
      aria-labelledby={title ? titleId : undefined}
      className={`min-w-0 rounded-xl border border-white/10 bg-card p-4 shadow-sm ${className}`}
    >
      {hasHeader ? (
        <header className="mb-4 flex items-start justify-between gap-3">
          <div className="flex min-w-0 items-start gap-2.5">
            {icon ? (
              <span className="mt-0.5 shrink-0 text-accent" aria-hidden="true">
                {icon}
              </span>
            ) : null}
            <div className="min-w-0">
              {title ? (
                <h2
                  id={titleId}
                  className="text-sm font-semibold tracking-tight text-slate-100"
                >
                  {title}
                </h2>
              ) : null}
              {description ? (
                <p className="mt-0.5 text-xs leading-5 text-slate-400">
                  {description}
                </p>
              ) : null}
            </div>
          </div>
          {action ? <div className="shrink-0">{action}</div> : null}
        </header>
      ) : null}
      {children}
    </section>
  );
}
