import { computed, List, Scroll, signal, View } from "nsh";
import { Input } from "nsh/base";
import { eligible, families, kinds, size, title, type FileRow, type Scope } from "../session";
import { Action, Note, Row, Title } from "./controls";

export type GroupBy = "month" | "albumKey" | "family";
const headings = {month:"По месяцам",albumKey:"Альбомы",family:"Типы файлов"};
const sorts = [
  ["shuffle","Вразброс"],["newest","Сначала новые"],["oldest","Сначала старые"],
  ["largest","Крупные"],["smallest","Мелкие"],["name","По имени А-Я"],["reverseName","По имени Я-А"],
];

export function Groups(p:{
  rows:FileRow[]; by:GroupBy; query:string; search:(q:string)=>void;
  select:(key:string)=>void; protect?:(album:string)=>void;
}) {
  const groups = computed(()=>{
    const result = new Map<string,FileRow[]>();
    for (const r of p.rows) {
      const key = r[p.by];
      if (!result.has(key)) result.set(key,[]);
      result.get(key)!.push(r);
    }
    return [...result].map(([key,rows])=>{
      const label = title(key,rows);
      const open = rows.filter(r=>!r.protected && (!r.verdict || r.verdict==="skip")).length;
      const marks = rows.filter(r=>r.verdict==="mark").length;
      const skipped = rows.filter(r=>r.verdict==="skip").length;
      const bytes = rows.reduce((n,r)=>n+Number(r.size),0);
      const unknown = rows.filter(r=>r.size===null).length;
      const locked = rows.every(r=>r.protected);
      const status = locked?"Защищено":open?`Осталось: ${open}`:marks?"Решения приняты":"Завершено";
      const detail = [status,skipped?`Отложено: ${skipped}`:"",marks?`Отмечено: ${marks}`:"",size(String(bytes)),unknown?`Без размера: ${unknown}`:""].filter(Boolean).join(" · ");
      return {key,label,detail,locked,done:rows.length-open,total:rows.length};
    }).filter(g=>g.label.toLowerCase().includes(p.query.trim().toLowerCase()))
      .sort((a,b)=>p.by==="month"?(a.key==="unknown"?1:b.key==="unknown"?-1:b.key.localeCompare(a.key)):a.label.localeCompare(b.label));
  });
  return <View class="flex-1 gap-3">
    <Title text={p.protect?"Защита альбомов":headings[p.by]}/>
    <Input value={p.query} onChange={e=>p.search(e.value)} placeholder="Поиск" accessibilityLabel="Поиск"
      class="min-h-12 rounded-2xl px-4 bg-card text-base text-foreground focus:border-primary focus:border"/>
    <If when={!groups().length}><Note text="Совпадений нет"/></If>
    <List class="flex-1" each={groups()} keyExtractor={g=>g.key}>
      {g=><Row label={g().label} detail={p.protect?(g().locked?"Снять защиту":"Исключить из просмотра"):g().detail}
        done={g().done} total={p.protect?0:g().total} press={()=>p.protect?p.protect(g().key):p.select(g().key)}/>}
    </List>
  </View>;
}

export function Filters(p:{scope:Scope;rows:FileRow[];start:(s:Scope)=>void}) {
  const draft = signal(p.scope);
  const group = () => draft().group;
  const count = () => p.rows.filter(r=>eligible(r,draft())).length;
  const update = (fields:Partial<Scope>)=>draft.set({...draft(),...fields});
  return <Scroll class="flex-1" contentClass="gap-3 pb-4">
    <Title text={title(group(),p.rows)}/>
    <Note text="Типы файлов"/>
    <View class="flex-row flex-wrap gap-2">
      <Each of={kinds}>{kind=>
        <Action label={families[kind()]} selected={draft().families.includes(kind())}
          tone={draft().families.includes(kind())?"primary":"quiet"}
          press={()=>update({families:draft().families.includes(kind())?draft().families.filter(f=>f!==kind()):[...draft().families,kind()]})}/>
      }</Each>
    </View>
    <Note text="Минимальный размер"/>
    <View class="flex-row flex-wrap gap-2">
      <Each of={[0,1,10,100]}>{n=>
        <Action label={n()?`${n()} МБ`:"Любой"} tone={draft().minimum===n()*1000000?"primary":"quiet"} press={()=>update({minimum:n()*1000000})}/>
      }</Each>
    </View>
    <Note text="Порядок"/>
    <View class="flex-row flex-wrap gap-2">
      <Each of={sorts}>{pair=>
        <Action label={pair()[1]} tone={draft().sort===pair()[0]?"primary":"quiet"} press={()=>update({sort:pair()[0]})}/>
      }</Each>
    </View>
    <Note text="Файлов за сеанс"/>
    <View class="flex-row flex-wrap gap-2">
      <Each of={[10,20,50,1000000]}>{n=>
        <Action grow label={n()>50?"Все":String(n())} tone={draft().limit===n()?"primary":"quiet"} press={()=>update({limit:n()})}/>
      }</Each>
    </View>
    <If when={!count()}><Note text="Нет доступных файлов. Измените фильтры или проверьте защиту альбома."/></If>
    <Action label={`Показать: ${Math.min(count(),draft().limit)}`} tone="primary" disabled={!count()} press={()=>p.start(draft())}/>
  </Scroll>;
}
