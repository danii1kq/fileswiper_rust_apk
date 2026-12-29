export const families = {photo:"Фото", video:"Видео", audio:"Аудио", document:"Документы"};
export type Family = keyof typeof families;
export const kinds = Object.keys(families) as Family[];
export type Mode = "practice" | "demo" | "selected";
export type Verdict = "mark" | "keep" | "skip";
export type FileRow = {
  index: number; family: Family; name: string; album: string; albumKey: string;
  month: string; size: string | null; canMark: boolean; protected: boolean;
  verdict: Verdict | null; session: number | null;
  uncertain?: boolean; trashed?: boolean;
};
export type Scope = {
  group: string; families: Family[]; minimum: number; limit: number; sort: string;
};
export type Snapshot = {
  rev: number; rows: FileRow[]; scope: Scope; cursor: number; total: number;
  session: number | null; current: number | null; canUndo: boolean; canRestore: boolean;
  operation:number; confirmed:number; unresolved:number; canceled:boolean; trash:number;
};
export const defaults: Scope = {group:"all",families:kinds,minimum:0,limit:20,sort:"shuffle"};
export const empty: Snapshot = {
  rev:0,rows:[],scope:defaults,cursor:0,total:0,session:null,current:null,canUndo:false,canRestore:false,
  operation:0,confirmed:0,unresolved:0,canceled:false,trash:0,
};

export function size(value: string | null) {
  if (value === null) return "Размер неизвестен";
  const n = Number(value);
  if (n < 1000) return `${n} Б`;
  if (n < 1000000) return `${Math.round(n/1000)} КБ`;
  return `${(n/1000000).toFixed(1).replace(".",",")} МБ`;
}

const months = ["Январь","Февраль","Март","Апрель","Май","Июнь","Июль","Август","Сентябрь","Октябрь","Ноябрь","Декабрь"];
export function title(key: string, rows: FileRow[]) {
  if (key === "all") return "Все файлы";
  if (key === "kept") return "Оставленные";
  if (key === "skipped") return "Отложенные";
  if (key === "unknown") return "Дата неизвестна";
  if (key.startsWith("album:")) return rows.find(r=>r.albumKey===key)?.album ?? "Альбом";
  if (kinds.includes(key as Family)) return families[key as Family];
  return `${months[Number(key.slice(5))-1]} ${key.slice(0,4)}`;
}

export function eligible(row: FileRow, scope: Scope) {
  if (row.protected || !scope.families.includes(row.family) || Number(row.size)<scope.minimum) return false;
  if (scope.group === "kept") return row.verdict === "keep";
  if (scope.group === "skipped") return row.verdict === "skip";
  return (row.verdict === null || row.verdict === "skip")
    && ["all",row.family,row.month,row.albumKey].includes(scope.group);
}

export function swipe(dx: number, dy: number, width: number) {
  const threshold = Math.max(84,Math.min(144, width * .3));
  if (Math.abs(dx) < threshold || Math.abs(dx) <= 1.4 * Math.abs(dy)) return null;
  return dx < 0 ? "mark" : "keep";
}
