import { useLayoutEffect, useEffect, useRef, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { App, Page, Navbar, Button, Chip, List, ListItem, Progressbar, Sheet, Radio, Preloader } from "konsta/react";
import { ArrowLeft, AudioLines, Check, ArrowRight, ArrowUpRight, Clapperboard, FileText, Files, Folder, FolderSearch, Image, Layers, RefreshCw, SlidersHorizontal, Trash2, Undo2, X } from "lucide-react";
import { families, fileCount, fileDate, fileInfo, orders, periodName, size, totalSize, type Family, type Period, type Sort } from "../src/session";
import type { Command, Model } from "../src/controller";
import { Deck, useDeckExit } from "./Deck";
import { Shuffle, ArrowDownUp, ChevronDown } from "lucide-react";
import { filterName, includesType, toggleType } from "../src/session";

declare global { interface Window { nsh:{postMessage(data:string):void} } }
export type Screen = Model & { dark:boolean; reduced:boolean; font:number };
export type Send = (action:string, details?:Partial<Command>)=>void;
type Props={m:Screen; send:Send};
const types={all:Files,photo:Image,video:Clapperboard,audio:AudioLines,document:FileText};

export function Tool({label,children,press,disabled=false}:{label:string;children:ReactNode;press:()=>void;disabled?:boolean}) {
  return <Button className="tool" inline clear rounded onClick={press} aria-label={label} disabled={disabled}>{children}</Button>;
}

function Brand() {
  return <span className="wordmark"><span className="logo"><Layers size={22} strokeWidth={2.4}/></span>FileSwiper</span>;
}

function Header({m,send}:Props) {
  const {page,state:s}=m;
  const home=page==="months" || page==="options", deck=page==="deck";
  const count=home?s.markCount:s.scopeCount;
  return <Navbar className="topbar" titleClassName="nav-title" centerTitle={false}
    left={!home && <Tool label="Назад" press={()=>send("back")}><ArrowLeft/></Tool>}
    title={home?<Brand/>:deck?periodName(s.period):"К удалению"}
    subtitle={deck?`${Math.min(s.cursor+1,s.total)} из ${s.total} · ${s.sort==="shuffle"?"Случайно · ":""}${filterName(s.family)}`:undefined}
    right={<div className="tools">
      {home && <Tool label="Фильтры" press={()=>send("options")}><SlidersHorizontal/></Tool>}
      {(home || deck) && <Tool label={`К удалению: ${count}`} disabled={!count} press={()=>send("review")}>
        <Trash2/>{count>0 && <span key={count} className="counter">{count}</span>}
      </Tool>}
    </div>}/>;
}

function Access({send,m}:Props) {
  return <section className="access enter">
    <div className="appname"><Brand/></div>
    <div className="intro">
      <div className="intro-stack" aria-hidden="true">
        <div className="intro-picture"/>
        <span className="discard"><X size={32} strokeWidth={3}/></span>
        <span className="retain"><Check size={32} strokeWidth={3}/></span>
      </div>
      <h1>Разбирайте файлы<br/>одним свайпом</h1>
      <p>Влево, чтобы убрать. Вправо, чтобы оставить. Перед удалением вы проверите список.</p>
    </div>
    <div className="actions">
      <Button disabled={m.busy} large rounded onClick={()=>send("request")}>Дать доступ ко всем файлам</Button>
      <Button disabled={m.busy} large rounded tonal onClick={()=>send("pick")}>Выбрать вручную</Button>
      <small>При ручном выборе доступен только просмотр</small>
    </div>
  </section>;
}

function Settings({m,send}:Props) {
  const s=m.state, open=m.page==="options";
  return <Sheet opened={open} onBackdropClick={()=>send("back")} role="dialog" aria-label="Параметры" aria-hidden={!open}>
    <div className="sheet-body" inert={!open}>
      <div className="handle"/>
      <div className="row"><h2>Сортировка файлов</h2><Tool label="Закрыть" press={()=>send("back")}><X/></Tool></div>
      <List className="choices">
        {(Object.keys(orders) as Sort[]).map(key=><ListItem key={key} label title={orders[key]}
          media={<Radio component="span" name="sort" value={key} checked={key===s.sort} onChange={()=>send("filter",{family:s.family,sort:key})}/>}/>)}
      </List>
      <h2>{s.device?"Память устройства":"Выбранные файлы"}</h2>
      <List className="choices">
        {!s.device && <ListItem link linkComponent="button" title="Дать доступ ко всем файлам" media={<Folder/>} onClick={()=>send("request")}/>}
        <ListItem link linkComponent="button" title="Обновить список" media={<RefreshCw/>} onClick={()=>send("load")}/>
        <ListItem link linkComponent="button" title="Выбрать вручную" subtitle="Только просмотр" media={<FolderSearch/>} onClick={()=>send("pick")}/>
        {!s.device && <ListItem link linkComponent="button" title="Отключить выбранные файлы" media={<X/>} onClick={()=>send("disconnect")}/>}
      </List>
    </div>
  </Sheet>;
}

function Month({g,send,m}:{g:Period;send:Send;m:Screen}) {
  const ref=useRef<HTMLButtonElement>(null);
  const [photo,setPhoto]=useState("");
  const s=m.state;
  const title=periodName(g.period);
  const volume=g.unknown===g.count?"":(g.unknown?"от ":"")+size(g.size);
  const complete=g.done===g.count;
  const percent=Math.floor(g.done*100/g.count);
  const all=!g.period;
  const available=!!g.covers?.length;
  useEffect(()=>{
    if (all || !available || m.busy || m.page!=="months" || photo) return;
    const node=ref.current!;
    let visible=false;
    const observer=new IntersectionObserver(([entry])=>{
      visible=entry.isIntersecting;
      if (visible) send("cover",{period:g.period});
      else send("unload",{period:g.period});
    },{rootMargin:"240px"});
    const receive=(event:Event)=>{
      const data=(event as CustomEvent).detail;
      if (visible && data.rev===s.rev && data.period===g.period && data.image) setPhoto(data.image);
    };
    window.addEventListener("month-cover",receive);
    observer.observe(node);
    return ()=>{observer.disconnect();window.removeEventListener("month-cover",receive);};
  },[m.busy,m.page,g.period,s.rev,all,available,photo]);
  useEffect(()=>{
    if (!photo) return;
    const observer=new IntersectionObserver(([entry])=>{
      if (!entry.isIntersecting) setPhoto("");
    },{rootMargin:"650px"});
    observer.observe(ref.current!);
    return ()=>observer.disconnect();
  },[photo]);
  const action=()=>send("open",{period:g.period});
  const label=[title,fileCount(g.count),volume,`Просмотрено ${g.done} из ${g.count}`,orders[s.sort]].filter(Boolean).join(", ");
  const info=<span className="volume">{fileCount(g.count)}{volume && " · "+volume}</span>;
  if (all) return <Button className="quick" onClick={action} aria-label={label}>
    <span className="quick-stack">{s.sort==="shuffle"?<Shuffle size={25}/>:<Files size={25}/>}</span>
    <span className="quick-title"><strong>За всё время</strong>{info}
      {!!g.done && <span className="quick-progress"><Progressbar className="meter" progress={g.done/g.count}/>{percent}%</span>}
    </span>
    <ArrowRight size={26} strokeWidth={2.5}/>
  </Button>;
  const Glyph=types[s.family as Family]??Files;
  const tone=Number(g.period.slice(5)) || 0;
  return <button ref={ref} className={`album shade-${tone%4}`} aria-label={label} onClick={action}>
    <span className="fallback" aria-hidden="true"><Glyph strokeWidth={1.4}/></span>
    {photo && <img className="album-photo" src={photo} draggable={false} alt=""/>}
    <span className="scrim"/>
    {info}
    <span className="album-bottom">
      <span className="month-name">{title}</span>
      <span className="meter-line">
        <span>{complete?"Готово":`${g.done} из ${g.count}`}</span>
        <span>{percent}%</span>
      </span>
      <Progressbar progress={g.done/g.count} className="meter"/>
    </span>
    <span className="launch">{complete?<Check/>:s.sort==="shuffle"?<Shuffle/>:<ArrowUpRight/>}</span>
  </button>;
}

function Library({m,send}:Props) {
  const s=m.state, [all,...months]=m.groups;
  return <>
    <section className="library enter" inert={m.page==="options"}>
      <Header m={m} send={send}/>
      <div className="filters" role="group" aria-label="Тип файлов">
        {(Object.keys(families) as Family[]).map(f=>{
          const selected=includesType(s.family,f), Glyph=selected?Check:types[f];
          return <button key={f} aria-label={families[f]} aria-pressed={selected} onClick={event=>{
            event.currentTarget.scrollIntoView({inline:"nearest",block:"nearest",behavior:m.reduced?"instant":"smooth"});
            const family=toggleType(s.family,f);
            if (s.family!==family) send("filter",{family,sort:s.sort});
          }}><Chip component="span" outline={!selected} media={<Glyph size={17}/>}>{f==="all"?"Все":families[f]}</Chip></button>
        })}
      </div>
      <div className="scroll">
        {!s.device && <p className="manual">Ручной выбор · Только просмотр</p>}
        {s.resume && <button className="resume" disabled={m.busy} onClick={()=>send("resume")}>
          <span className="resume-icon">{s.resume.sort==="shuffle"?<Shuffle/>:<Layers/>}</span>
          <span><strong>Продолжить</strong>
            <small>{periodName(s.resume.period)} · {filterName(s.resume.family)}</small>
            <small>{orders[s.resume.sort]} · Осталось {s.resume.remaining}</small>
          </span>
          <ArrowRight/>
        </button>}
        {all?<div className="albums">
          <div className="modes" role="group" aria-label="Порядок просмотра">
            <button aria-pressed={s.sort!=="shuffle"} onClick={()=>s.sort==="shuffle"?send("filter",{family:s.family,sort:"oldest"}):send("options")}>
              <ArrowDownUp size={17}/>{orders[s.sort==="shuffle"?"oldest":s.sort]}<ChevronDown size={15}/>
            </button>
            <button aria-pressed={s.sort==="shuffle"} onClick={()=>send("filter",{family:s.family,sort:s.sort==="shuffle"?"oldest":"shuffle"})}>
              <Shuffle size={18}/>Случайно
            </button>
          </div>
          <Month g={all} send={send} m={m}/>
          <div className="row caption"><h2>По месяцам</h2><small>Осталось {fileCount(all.count-all.done)}</small></div>
          {months.map(g=><Month key={s.rev+":"+g.period} g={g} send={send} m={m}/>)}
        </div>:m.busy?<Preloader/>:<div className="empty">
          <FolderSearch size={44}/><h2>{s.count?"По этому фильтру файлов нет":"Файлы не найдены"}</h2>
          {s.family!=="all"?<Button rounded onClick={()=>send("filter",{family:"all",sort:s.sort})}>Сбросить фильтры</Button>:
            <Button rounded onClick={()=>send("load")}>Обновить</Button>}
        </div>}
      </div>
    </section>
    <Settings m={m} send={send}/>
  </>;
}

function NextBatch({m,send}:Props) {
  const count=m.globalReview?m.state.markCount:m.state.scopeCount;
  if (!count) return null;
  return <Button large rounded disabled={m.busy} onClick={()=>send("nextBatch")}>
    {m.state.failed?"Проверить оставшиеся":"Проверить следующие"} {Math.min(100,count)}
  </Button>;
}

function Thumbnail({row,m,send}:Props & {row:Screen["state"]["marks"][number]}) {
  const ref=useRef<HTMLSpanElement>(null);
  const [image,setImage]=useState("");
  const Icon=types[row.family];
  useEffect(()=>{
    if (m.busy || (row.family!=="photo" && row.family!=="video")) return;
    let visible=false;
    const observer=new IntersectionObserver(([entry])=>{
      visible=entry.isIntersecting;
      if (!visible) setImage("");
      send(visible?"cover":"unload",{index:row.index});
    },{rootMargin:"180px"});
    const receive=(event:Event)=>{
      const data=(event as CustomEvent).detail;
      if (visible && data.rev===m.state.rev && data.index===row.index && data.image) setImage(data.image);
    };
    window.addEventListener("month-cover",receive);
    observer.observe(ref.current!);
    return ()=>{observer.disconnect();window.removeEventListener("month-cover",receive);};
  },[m.busy,m.state.rev,row.index,row.family]);
  return <span ref={ref} className="thumbnail" aria-hidden>
    {image?<img src={image} alt="" draggable={false} onError={()=>setImage("")}/>:<Icon/>}
    {!!image && row.family==="video" && <Clapperboard size={16}/>}
  </span>;
}

function Review({m,send}:Props) {
  const scroll=useRef<HTMLDivElement>(null);
  useLayoutEffect(()=>{scroll.current!.scrollTop=m.reviewScroll??0;},[m.reviewScroll]);
  const {marks:rows,family,period,markCount,scopeCount}=m.state;
  const count=m.globalReview?markCount:scopeCount;
  return <section className="column enter">
    <Header m={m} send={send}/>
    <div className="scroll" ref={scroll}>
      <div className="summary">
        <small>{m.globalReview?"Все отметки":periodName(period)+" · "+filterName(family)}</small>
        <h1>{rows.length?totalSize(rows):"Группа пуста"}</h1>
        <p>{rows.length<count?`На проверке ${rows.length} из ${count}`:fileCount(rows.length)} · Пока всё на месте</p>
      </div>
      <ul className="review-list">
        {rows.map(row=><li key={row.index} className="review-file">
          <button className="review-open" aria-label={"Просмотреть "+row.name}
            onClick={()=>send("inspect",{index:row.index,offset:scroll.current?.scrollTop})}>
            <Thumbnail key={m.state.rev+":"+row.index} row={row} m={m} send={send}/>
            <span className="review-meta">
              <strong>{row.name.length>24?<><span>{row.name.slice(0,-10)}</span>{row.name.slice(-10)}</>:row.name}</strong><small>{fileDate(row).detail}</small><small>{fileInfo(row)}</small>
            </span>
          </button>
          <Tool label={"Оставить "+row.name} press={()=>send("unmark",{index:row.index})}><Undo2/></Tool>
        </li>)}
      </ul>
    </div>
    <div className="actions">{rows.length?<Button large rounded disabled={m.busy} onClick={()=>send("continue",{offset:scroll.current?.scrollTop})}>Продолжить</Button>:<NextBatch m={m} send={send}/>}</div>
  </section>;
}

function Root() {
  const [incoming,set]=useState<Screen>();
  const {m,hold,attempt,leaving}=useDeckExit(incoming);
  useEffect(()=>{
    const receive=(e:MessageEvent)=>{
      if(typeof e.data!=="string") return;
      const next=JSON.parse(e.data);
      if (next.cover) {
        window.dispatchEvent(new CustomEvent("month-cover",{detail:next}));
        return;
      }
      document.documentElement.classList.toggle("dark",next.dark);
      document.documentElement.classList.toggle("reduce",next.reduced);
      document.documentElement.style.fontSize=(16*next.font)+"px";
      set(prev=>({...next,preview:next.preview??prev?.preview??"",nextPreview:next.nextPreview??prev?.nextPreview??""}));
    };
    window.addEventListener("message",receive);
    window.nsh.postMessage("ready");
    return ()=>window.removeEventListener("message",receive);
  },[]);
  if (!m) return null;
  const {state:s,page}=m;
  const send:Send=(action,details={})=>{
    if (!m.busy && !leaving) window.nsh.postMessage(JSON.stringify({...details,action,rev:s.rev}));
  };
  const props={m,send};
  const home=page==="months" || page==="options";
  return <App theme="material" safeAreas={false}>
    <Page className="screen">
      <main aria-busy={m.busy}>
        {m.notice && <div role="status" className="notice">{m.notice}</div>}
        {m.error?<section className="empty"><h2>Список недоступен</h2><p>Проверьте доступ и свободное место.</p>
          <Button rounded onClick={()=>send("load")}>Обновить</Button><Button clear onClick={()=>send("pick")}>Выбрать вручную</Button></section>:
          !s.count && !s.device && !s.rev && m.busy?<div className="empty"><Preloader/>Проверяем файлы…</div>:
          !s.count && !s.device?<Access {...props}/>:home?<Library {...props}/>:page==="deck"?
          <section className={m.playing?"column player-rail":"column enter"}>{!m.playing && <Header {...props}/>}<Deck {...props} hold={hold} attempt={attempt}/></section>:
          page==="review"?<Review {...props}/>:page==="result"?
          <section className="empty enter"><Check size={48}/><h1>В корзине: {s.confirmed??0}</h1>
            {!!s.failed && <p>Остались отмеченными: {s.failed}. Проверьте доступ.</p>}
            {!!s.confirmed && <p>Восстановление и очистка доступны в системной корзине.</p>}
            <NextBatch {...props}/>
            <Button large rounded onClick={()=>send("load")}>Готово</Button>
          </section>:null}
      </main>
    </Page>
  </App>;
}
createRoot(document.getElementById("root")!).render(<Root/>);
