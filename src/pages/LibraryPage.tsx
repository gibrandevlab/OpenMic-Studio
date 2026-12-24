import { useState } from "react";
import { Library } from "lucide-react";
import { PageHeader } from "../components/PageHeader";
import { Card } from "../components/ui/Card";
import { Select } from "../components/ui/Select";
import {
  MOCK_RECORDINGS,
  RECORDING_FILTER_OPTIONS,
} from "../data/mock";

export function LibraryPage() {
  const [filter, setFilter] = useState("all");

  const recordings = MOCK_RECORDINGS.filter(
    (recording) => filter === "all" || recording.format === filter,
  );

  return (
    <div>
      <PageHeader
        title="Library"
        description="Daftar rekaman yang tersimpan (data mock)."
      />

      <Card
        title="Rekaman"
        description={`${recordings.length} dari ${MOCK_RECORDINGS.length} rekaman`}
        icon={<Library size={16} />}
        action={
          <Select
            label="Filter format"
            hideLabel
            size="sm"
            value={filter}
            options={RECORDING_FILTER_OPTIONS}
            onChange={setFilter}
            className="w-36"
          />
        }
      >
        {recordings.length === 0 ? (
          <p className="py-6 text-center text-sm text-slate-400">
            Tidak ada rekaman untuk format ini.
          </p>
        ) : (
          <table className="w-full table-fixed border-collapse text-left text-sm">
            <caption className="sr-only">
              Daftar rekaman beserta durasi, format, dan ukuran berkas
            </caption>
            <colgroup>
              <col />
              <col className="w-16" />
              <col className="w-14" />
              <col className="w-20" />
            </colgroup>
            <thead>
              <tr className="text-xs text-slate-500">
                <th scope="col" className="pb-2 pr-3 font-medium">
                  Nama
                </th>
                <th scope="col" className="pb-2 pr-3 font-medium">
                  Durasi
                </th>
                <th scope="col" className="pb-2 pr-3 font-medium">
                  Format
                </th>
                <th scope="col" className="pb-2 text-right font-medium">
                  Ukuran
                </th>
              </tr>
            </thead>
            <tbody>
              {recordings.map((recording) => (
                <tr
                  key={recording.id}
                  className="border-t border-white/5"
                >
                  <td className="py-2.5 pr-3">
                    <p className="truncate text-slate-100">
                      {recording.name}
                    </p>
                    <p className="truncate text-xs text-slate-500">
                      {recording.createdAt}
                    </p>
                  </td>
                  <td className="py-2.5 pr-3 tabular-nums text-slate-300">
                    {recording.duration}
                  </td>
                  <td className="py-2.5 pr-3 uppercase text-slate-400">
                    {recording.format}
                  </td>
                  <td className="py-2.5 text-right tabular-nums text-slate-300">
                    {recording.sizeMb.toFixed(1)} MB
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
    </div>
  );
}
