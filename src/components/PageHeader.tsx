interface PageHeaderProps {
  title: string;
  description: string;
}

export function PageHeader({ title, description }: PageHeaderProps) {
  return (
    <header className="mb-4">
      <h1 className="text-lg font-semibold tracking-tight text-slate-100">
        {title}
      </h1>
      <p className="mt-0.5 text-sm text-slate-400">{description}</p>
    </header>
  );
}
