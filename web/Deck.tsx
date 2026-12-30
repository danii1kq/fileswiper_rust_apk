import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { Button, Preloader, Progressbar } from "konsta/react";
import { AudioLines, Check, Clapperboard, Expand, FileText, FolderOpen, Image, SkipForward, Trash2, Undo2 } from "lucide-react";
import { families, fileDate, size, swipe, swipeDistance, swipeDuration, type Verdict } from "../src/session";
import type { Screen, Send } from "./main";
import { Play } from "lucide-react";

type Props={m:Screen; send:Send};
const types={photo:Image,video:Clapperboard,audio:AudioLines,document:FileText};
const labels={mark:"Убрать",skip:"Пропуск",keep:"Оставить"};

function Artwork({src}:{src:string}) {
  return <>
    <img draggable={false} className="ambient" alt="" src={src}/>
    <img draggable={false} className="original" alt="" src={src}/>
  </>;
}

function Card({m,send,undo,hold}:Props & {undo:Verdict|null;hold:(ms:number)=>void}) {
  const restored=useRef(undo);
  const s=m.state, item=s.current!, Icon=types[item.family], date=fileDate(item);
  const Next=s.nextFamily?types[s.nextFamily]:Check;
  const rail=useRef<HTMLDivElement>(null);
  const stage=useRef<HTMLButtonElement>(null);
  const behind=useRef<HTMLDivElement>(null);
  const shade=useRef<HTMLSpanElement>(null);
  const cue=useRef<HTMLSpanElement>(null);
  const start=useRef<{id:number;x:number;y:number;time:number;last:number;velocity:number;width:number}|null>(null);
  const moved=useRef(false), locked=useRef(false);
  const [exiting,setExiting]=useState(false);
  const left=item.canMark?"mark":"skip";
  const media=item.family==="audio" || item.family==="video";
  const action=(name:string)=>send(name,{index:item.index});
  const reduced=m.reduced || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const distance=(dx:number)=>Math.max(-8,Math.min(8,dx/22));
  const pose=(x:number,y:number,angle:number)=>`translate3d(${x}px,${y}px,0) rotate(${angle}deg)`;

  // Keep pointer updates on the two card layers, outside React's render path.
  function lift(fraction:number) {
    if (!behind.current || !shade.current || reduced) return;
    behind.current.style.transform=fraction?`translateY(${-10*(1-fraction)}px) scale(${.936+.064*fraction})`:"";
    shade.current.style.opacity=fraction?String(.44*(1-fraction)):"";
  }
  function feedback(v:Verdict,progress:number,ready:boolean) {
    const deck=rail.current!, label=cue.current!;
    if (deck.dataset.direction!==v) deck.dataset.direction=v;
    if (ready) deck.dataset.ready=v;
    else delete deck.dataset.ready;
    label.style.opacity=String(progress);
    label.style.transform=reduced?"none":`scale(${.78+.22*progress}) rotate(${v==="keep"?-9:9}deg)`;
  }
  function settle() {
    if (locked.current) return;
    start.current=null;
    const deck=rail.current!;
    delete deck.dataset.dragging;
    delete deck.dataset.ready;
    cue.current!.style.opacity="0";
    stage.current!.style.transform="";
    lift(0);
  }
  function commit(v:Verdict,speed=0) {
    if (locked.current || m.busy || (v==="mark" && s.marks.length>=100)) return;
    locked.current=true;
    setExiting(true);
    const card=stage.current!, deck=rail.current!, side=v==="keep"?1:-1;
    const width=start.current?.width??card.clientWidth;
    start.current=null;
    delete deck.dataset.dragging;
    feedback(v,1,true);
    const duration=reduced || m.playing || !card.animate?0:swipeDuration(speed);
    if (duration) {
      const travel=side*Math.max(width*1.32,(window.innerWidth+width)/2+80);
      card.animate([
        {transform:card.style.transform||pose(0,0,0),opacity:1},
        {transform:pose(travel,-34,side*15),opacity:.6}
      ],{duration,easing:"cubic-bezier(.25,.46,.55,1)",fill:"forwards"});
      lift(1);
    }
    hold(duration);
    action(v);
  }
  function down(e:PointerEvent<HTMLButtonElement>) {
    if (locked.current || m.busy || !e.isPrimary || e.button!==0) return;
    moved.current=false;
    start.current={id:e.pointerId,x:e.clientX,y:e.clientY,time:e.timeStamp,last:e.clientX,velocity:0,width:e.currentTarget.clientWidth};
    e.currentTarget.setPointerCapture(e.pointerId);
  }
  function move(e:PointerEvent<HTMLButtonElement>,release=false) {
    const pos=start.current;
    if (!pos || e.pointerId!==pos.id) return;
    const dx=e.clientX-pos.x, dy=e.clientY-pos.y;
    if (Math.abs(dx)>8 || Math.abs(dy)>8) moved.current=true;
    if (!moved.current) {if (release) settle();return;}
    const elapsed=e.timeStamp-pos.time;
    if (e.clientX!==pos.last || elapsed>75) {
      const speed=(e.clientX-pos.last)/Math.max(8,elapsed);
      pos.velocity=elapsed>75?speed:.3*pos.velocity+.7*speed;
      pos.last=e.clientX;
      pos.time=e.timeStamp;
    }
    const card=e.currentTarget;
    const verdict=swipe(dx,dy,pos.width,pos.velocity);
    const v=verdict==="mark"?left:verdict;
    if (release) { if (v) commit(v,pos.velocity); else settle(); return; }
    if (Math.abs(dx)<Math.abs(dy) && !card.style.transform) return;
    const deck=rail.current!;
    if (!deck.dataset.dragging) deck.dataset.dragging="true";
    card.style.transform=pose(dx,reduced?0:dy*.22,reduced?0:distance(dx));
    const amount=Math.min(1,Math.abs(dx)/swipeDistance(pos.width));
    feedback(dx<0?left:"keep",v?1:amount*.82,!!v);
    lift(Math.min(1,Math.abs(dx)/(pos.width*.64)));
  }

  return <div className="deck" ref={rail} data-undo={restored.current}>
    <div className="stage">
      <div className="behind" ref={behind} aria-hidden="true">
        {m.nextPreview?<Artwork src={m.nextPreview}/>:<Next size={64} strokeWidth={1.5}/>}
        <span className="shade" ref={shade}/>
      </div>
      <div className="front">
        <button className="preview" ref={stage} aria-label={(media?"Воспроизвести: ":"Просмотреть: ")+item.name}
          onPointerDown={down} onPointerMove={e=>move(e)} onPointerUp={e=>move(e,true)}
          onPointerCancel={settle} onLostPointerCapture={e=>{if(start.current?.id===e.pointerId)settle();}}
          onContextMenu={e=>e.preventDefault()}
          onClick={e=>{if(!m.busy && !locked.current && (!moved.current || !e.detail)) action(media?"play":"inspect");}}>
          {m.preview.startsWith("data:image/")?<Artwork src={m.preview}/>:
            m.preview?<span className="text-preview">{m.preview}</span>:
            m.loadingPreview?<Preloader/>:<span className="placeholder"><Icon size={68} strokeWidth={1.4}/>
              {item.name.includes(".")?item.name.split(".").pop()!.slice(0,10).toUpperCase():families[item.family]}
            </span>}
          <span className="file-chip"><Icon size={16}/>{item.size===null?families[item.family]:size(item.size)}</span>
          {media?<span className="play"><Play size={30} fill="currentColor"/></span>:<span className="zoom"><Expand size={18}/></span>}
          <span className="stamp" ref={cue} aria-hidden="true">
            <span>{item.canMark?<Trash2/>:<SkipForward/>}{labels[left]}</span>
            <span><Check/>{labels.keep}</span>
          </span>
        </button>
      </div>
    </div>
    <div className="rail" inert={exiting}>
      <div className="metadata">
        <button aria-label="Просмотреть файл" aria-description={date.detail+" · "+item.name} onClick={()=>action("inspect")}>
          <time dateTime={item.date?.local}><b>{date.day}</b>{date.time && <span>{date.time}</span>}</time>
          <span className="filename"><span>{item.name}</span>{item.album && <span>{item.album}</span>}</span>
        </button>
        <Button inline clear className="tool" aria-label="Показать в папке" onClick={()=>action("folder")}><FolderOpen/></Button>
      </div>
      {!item.canMark && <small>Для этого файла корзина недоступна</small>}
      <div className="swipe-buttons">
        <Button large rounded tonal className={item.canMark?"mark":"skip"} onClick={()=>commit(left)} disabled={m.busy}>
          {item.canMark?<Trash2/>:<SkipForward/>}{labels[left]}
        </Button>
        <Button inline clear className="tool" aria-label="Отменить шаг" disabled={m.busy || !s.canUndo}
          onClick={()=>{if(!locked.current)send("undo");}}><Undo2/></Button>
        <Button large rounded className="keep" onClick={()=>commit("keep")} disabled={m.busy}><Check/>Оставить</Button>
      </div>
    </div>
  </div>;
}

// Hold the outgoing card through its animation even when the final swipe
// routes directly to review. File decisions are still sent immediately.
export function useDeckExit(incoming:Screen|undefined) {
  const [leaving,setLeaving]=useState<{screen:Screen;end:number}|null>(null);
  const [attempt,setAttempt]=useState(0);
  const pending=leaving && leaving.screen.state.rev===incoming?.state.rev;
  useLayoutEffect(()=>{
    if (!leaving) return;
    // Save in parallel with the exit. Remount even on a dropped bridge
    // message so the previous card never remains locked off screen.
    const timer=setTimeout(()=>{setAttempt(n=>n+1);setLeaving(null);},pending?900:Math.max(0,leaving.end-performance.now()));
    return ()=>clearTimeout(timer);
  },[leaving,pending]);
  return {
    m:leaving?.screen??incoming,attempt,leaving:!!leaving,
    hold:(ms:number)=>{if(incoming)setLeaving({screen:incoming,end:performance.now()+ms});},
  };
}

export function Deck({m,send,attempt,hold}:Props & {attempt:number;hold:(ms:number)=>void}) {
  const s=m.state;
  const previous=useRef(s);
  const undo=s.cursor===previous.current.cursor-1?previous.current.undoVerdict:null;
  useLayoutEffect(()=>{previous.current=s;},[s]);
  return <>
    <Progressbar className="position" progress={m.state.cursor/Math.max(1,m.state.total)}/>
    {s.current?<Card key={s.rev+":"+s.current.index+":"+attempt} m={m} send={send} undo={undo}
      hold={hold}/>:<div className="empty enter">
      <Check size={54}/><h1>Всё просмотрено</h1>
      {!!s.marks.length && <Button rounded large onClick={()=>send("review")}>Проверить список ({s.marks.length})</Button>}
      {s.canUndo && <Button rounded tonal onClick={()=>send("undo")}>Отменить шаг</Button>}
      <Button rounded tonal onClick={()=>send("back")}>Выбрать другой месяц</Button>
      {!!s.total && <Button clear onClick={()=>send("restart")}>Посмотреть заново</Button>}
    </div>}
  </>;
}
