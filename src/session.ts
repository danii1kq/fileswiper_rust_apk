export const families = {all:"Все файлы", photo:"Фото", video:"Видео", audio:"Аудио", document:"Документы"};
export const orders = {largest:"Сначала крупные", newest:"Сначала новые", oldest:"Сначала старые", name:"По имени"};
export type Family = keyof typeof families;
export type Sort = keyof typeof orders;
export type Verdict = "mark" | "keep" | "skip";
export type Period = {period:string; count:number; done:number; size:string; unknown:number; covers:number[]};
export type ViewerPage = {
  kind:"image"|"pdf"|"text"|"video"|"audio"; data:string; pages:number; truncated?:boolean;
};
export type FileRow = {
  index:number; family:Exclude<Family,"all">; name:string; album:string;
  month:string; size:string|null; canMark:boolean;
};
export type Snapshot = {
  rev:number; device:boolean; count:number; family:Family; sort:Sort; period:string;
  cursor:number; total:number; current:FileRow|null; next:number|null;
  canUndo:boolean; marks:FileRow[]; interrupted?:boolean; confirmed?:number; failed?:number;
};
export type Source = {
  run(revision:number, request:string):Promise<string>;
  periods(revision:number):Promise<string>;
  preview(revision:number, index:number):Promise<string|null|undefined>;
  inspect(revision:number, index:number, page:number):Promise<string|null|undefined>;
  playSelected(revision:number, index:number):Promise<boolean>;
};
export const empty:Snapshot = {
  rev:0, device:false, count:0, family:"all", sort:"largest", period:"", cursor:0, total:0,
  current:null, next:null, canUndo:false, marks:[],
};

export function size(value:string|number|null) {
  if (value===null) return "Размер неизвестен";
  let n=Number(value), unit=0;
  while (n>=1000 && unit<4) { n/=1000; unit++; }
  return `${Number(n.toFixed(n<100 ? 1 : 0)).toString().replace(".",",")} ${["Б","КБ","МБ","ГБ","ТБ"][unit]}`;
}

export function totalSize(rows:FileRow[]) {
  return size(rows.reduce((n,row)=>n+Number(row.size),0));
}

const months=["янв","фев","мар","апр","май","июн","июл","авг","сен","окт","ноя","дек"];
const fullMonths=["Январь","Февраль","Март","Апрель","Май","Июнь","Июль","Август","Сентябрь","Октябрь","Ноябрь","Декабрь"];
export function periodName(key:string) {
  if (!key) return "За всё время";
  const name=fullMonths[Number(key.slice(5))-1];
  return name ? `${name} ${key.slice(0,4)}` : "Без даты";
}
export function fileCount(n:number) {
  const last=n%10;
  const word=n%100>=11 && n%100<=14 ? "файлов" : last===1 ? "файл" : last>=2 && last<=4 ? "файла" : "файлов";
  return `${n} ${word}`;
}
export function location(row:FileRow) {
  const month=months[Number(row.month.slice(5))-1];
  return [row.album,month ? `${month} ${row.month.slice(0,4)}` : ""].filter(Boolean).join("  ·  ") || families[row.family];
}

export const swipeDistance=(width:number)=>Math.max(84,Math.min(144,width*.3));

export function swipe(dx:number, dy:number, width:number) {
  if (Math.abs(dx)<swipeDistance(width) || Math.abs(dx)<=1.4*Math.abs(dy)) return null;
  return dx<0 ? "mark" : "keep";
}
