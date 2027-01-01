export const families = {all:"Все файлы", photo:"Фото", video:"Видео", audio:"Аудио", document:"Документы"};
export const orders = {oldest:"Сначала старые", newest:"Сначала новые", shuffle:"Случайно", largest:"Сначала крупные", name:"По имени"};
export type Family = keyof typeof families;
const kinds=(Object.keys(families) as Family[]).filter(k=>k!=="all");
export const includesType=(filter:string,kind:Family)=>filter.split(",").includes(kind);
export function toggleType(filter:string,kind:Family) {
  if (kind==="all") return "all";
  const next=kinds.filter(k=>includesType(filter,k)!==(k===kind));
  return next.length && next.length!==kinds.length?next.join(","):"all";
}
export function validFilter(filter:string) {
  if (filter==="all") return true;
  const selected=kinds.filter(k=>includesType(filter,k));
  return selected.length>0 && selected.length<kinds.length && filter===selected.join(",");
}
export const filterName=(filter:string)=>filter.split(",").map(k=>families[k as Family]).join(" + ");
export type Sort = keyof typeof orders;
export type Verdict = "mark" | "keep" | "skip";
export type Period = {period:string; count:number; done:number; size:string; unknown:number; covers:number[]};
export type ViewerPage = {
  kind:"image"|"pdf"|"text"|"video"|"audio"; data:string; pages:number; truncated?:boolean;
};
export type FileRow = {
  index:number; family:Exclude<Family,"all">; name:string; album:string;
  date:{local:string; source:"taken"|"modified"|"added"}|null;
  month:string; size:string|null; canMark:boolean;
};
export type Snapshot = {
  resume?:{period:string;family:string;sort:Sort;remaining:number}|null;
  rev:number; device:boolean; count:number; family:string; sort:Sort; period:string;
  cursor:number; total:number; current:FileRow|null; next:number|null;
  nextFamily:FileRow["family"]|null; undoVerdict:Verdict|null;
  canUndo:boolean; markCount:number; scopeCount:number; marks:FileRow[]; reviewOpen?:boolean; interrupted?:boolean; confirmed?:number; failed?:number;
};
export type Source = {
  run(revision:number, request:string):Promise<string>;
  periods(revision:number):Promise<string>;
  preview(revision:number, index:number):Promise<string|null|undefined>;
  inspect(revision:number, index:number, page:number):Promise<string|null|undefined>;
  playSelected(revision:number, index:number):Promise<boolean>;
};
export const empty:Snapshot = {
  rev:0, device:false, count:0, family:"all", sort:"oldest", period:"", cursor:0, total:0,
  current:null, next:null, nextFamily:null, undoVerdict:null, canUndo:false, markCount:0, scopeCount:0, marks:[],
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

const dateMonths=["января","февраля","марта","апреля","мая","июня","июля","августа","сентября","октября","ноября","декабря"];
const dateSources={taken:"Снято",modified:"Изменено",added:"Добавлено"};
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
// Rust has already applied the device time zone used for the month cover.
export function fileDate(row:FileRow) {
  if (!row.date) return {day:"Без даты",time:"",detail:"Дата неизвестна"};
  const [date,time]=row.date.local.split("T");
  const [year,month,day]=date.split("-");
  return {
    day:`${Number(day)} ${dateMonths[Number(month)-1]} ${year}`,time,
    detail:`${dateSources[row.date.source]} ${day}.${month}.${year}, ${time}`,
  };
}
export function fileInfo(row:FileRow) {
  return size(row.size)+"  ·  "+(row.album || families[row.family]);
}

export const swipeDuration=(speed=0)=>Math.max(110,180-Math.abs(speed)*48);
export const swipeDistance=(width:number)=>Math.max(64,Math.min(118,width*.24));

// The cue reflects distance only. A recent burst can still commit on release.
export function releaseSpeed(sample:{last:number;time:number;velocity:number},x:number,time:number) {
  const elapsed=time-sample.time;
  if (x!==sample.last || elapsed>75) {
    const speed=(x-sample.last)/Math.max(8,elapsed);
    sample.velocity=elapsed>75 || speed*sample.velocity<=0?speed:.3*sample.velocity+.7*speed;
    sample.last=x;
    sample.time=time;
  }
  return sample.velocity;
}

export function swipe(dx:number, dy:number, width:number,velocity=0) {
  const flick=Math.abs(dx)>=42 && Math.sign(dx)*velocity>=.55;
  if ((!flick && Math.abs(dx)<swipeDistance(width)) || Math.abs(dx)<=1.25*Math.abs(dy)) return null;
  return dx<0 ? "mark" : "keep";
}
