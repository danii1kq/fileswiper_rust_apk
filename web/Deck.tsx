import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { Button, Preloader, Progressbar } from "konsta/react";
import { AudioLines, Check, Clapperboard, Expand, FileText, FolderOpen, Image, SkipForward, Trash2, Undo2 } from "lucide-react";
import { families, fileDate, fileInfo, swipe, type Verdict } from "../src/session";
import type { Screen, Send } from "./main";
import { Play } from "lucide-react";

type Props={m:Screen; send:Send};
const types={photo:Image,video:Clapperboard,audio:AudioLines,document:FileText};
const labels={mark:"Убрать",skip:"Пропуск",keep:"Оставить"};

function Card({m,send,undo,hold}:Props & {undo:boolean;hold:(ms:number)=>void}) {
  const restored=useRef(undo);
  const s=m.state, item=s.current!, Icon=types[item.family];
  const stage=useRef<HTMLButtonElement>(null);
  const start=useRef<{id:number;x:number;y:number;time:number;last:number;velocity:number;width:number}|null>(null);
  const moved=useRef(false), locked=useRef(false);
  const [exiting,setExiting]=useState(false);
  const [hint,setHint]=useState<Verdict|null>(null);
  const left=item.canMark?"mark":"skip";
  const media=item.family==="audio" || item.family==="video";
  const action=(name:string)=>send(name,{index:item.index});

  function settle() {
    start.current=null;
    setHint(null);
    if (stage.current) {
      stage.current.style.transition="";
      stage.current.style.transform="";
    }
  }
  function commit(v:Verdict, speed=0) {
    if (locked.current || m.busy || (v==="mark" && s.marks.length>=100)) return;
    locked.current=true;
    setExiting(true);
    start.current=null;
    const card=stage.current!;
    const side=v==="keep"?1:-1;
    setHint(v);
    if (!m.reduced && card.animate) {
      const duration=Math.max(130,210-Math.abs(speed)*58);
      card.animate([
        {transform:card.style.transform||"none"},
        {transform:`translateX(${side*118}%) rotate(${side*8}deg)`,opacity:0}
      ],{duration,easing:"cubic-bezier(.25,.48,.48,1)",fill:"forwards"});
      hold(duration);
    }
    action(v);
    if (m.reduced || !card.animate) hold(0);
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
    if (Math.abs(dx)>10 || Math.abs(dy)>10) moved.current=true;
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
    card.style.transition="none";
    const tilt=m.reduced?0:Math.max(-6,Math.min(6,dx/30));
    card.style.transform=`translate3d(${dx}px,${m.reduced?0:dy*.14}px,0) rotate(${tilt}deg)`;
    setHint(v);
  }
  return <div className={restored.current?"deck restored":"deck"}>
    <div className="stage" data-action={hint}>
      <button className="preview" ref={stage} aria-label={(media?"Воспроизвести: ":"Просмотреть: ")+item.name}
        onPointerDown={down} onPointerMove={e=>move(e)} onPointerUp={e=>move(e,true)}
        onPointerCancel={settle} onLostPointerCapture={e=>{if(start.current?.id===e.pointerId)settle();}}
        onContextMenu={e=>e.preventDefault()}
        onClick={e=>{if(!m.busy && !locked.current && (!moved.current || !e.detail)) action(media?"play":"inspect");}}>
        {m.preview.startsWith("data:image/")?<>
          <img draggable={false} className="ambient" alt="" src={m.preview}/>
          <img draggable={false} alt="" src={m.preview}/>
        </>:
          m.preview?<span className="text-preview">{m.preview}</span>:
          m.loadingPreview?<Preloader/>:<span className="placeholder"><Icon size={68} strokeWidth={1.4}/>
            {item.name.includes(".")?item.name.split(".").pop()!.slice(0,10).toUpperCase():families[item.family]}
          </span>}
        {media?<span className="play"><Play size={30} fill="currentColor"/></span>:<span className="zoom"><Expand size={18}/></span>}
      </button>
      {hint && <span className="hint">{hint==="mark"?"К удалению":labels[hint]}</span>}
    </div>
    <div className="rail" inert={exiting}>
      <div className="metadata">
        <button aria-label="Просмотреть файл" onClick={()=>action("inspect")}><b>{item.name}</b>
          <span>{fileDate(item).detail}</span><span>{fileInfo(item)}</span></button>
        <Button inline clear className="tool" aria-label="Показать в папке" onClick={()=>action("folder")}><FolderOpen/></Button>
      </div>
      {!item.canMark && <small>Для этого файла корзина недоступна</small>}
      <div className="swipe-buttons">
        <Button large rounded tonal className={item.canMark?"mark":""} onClick={()=>void commit(left)} disabled={m.busy}>
          {item.canMark?<Trash2/>:<SkipForward/>}{labels[left]}
        </Button>
        <Button inline clear className="tool" aria-label="Отменить шаг" disabled={m.busy || !s.canUndo}
          onClick={()=>{if(!locked.current)send("undo");}}><Undo2/></Button>
        <Button large rounded onClick={()=>void commit("keep")} disabled={m.busy}><Check/>Оставить</Button>
      </div>
    </div>
  </div>;
}

export function Deck({m,send}:Props) {
  const [leaving,setLeaving]=useState<{screen:Screen;end:number}|null>(null);
  const [attempt,setAttempt]=useState(0);
  const pending=leaving && leaving.screen.state.rev===m.state.rev;
  const screen=leaving?.screen??m, s=screen.state;
  useLayoutEffect(()=>{
    if (!leaving) return;
    // Save in parallel with the exit. Remount even on a dropped bridge
    // message so the previous card never remains locked off screen.
    const timer=setTimeout(()=>{setAttempt(n=>n+1);setLeaving(null);},pending?900:Math.max(0,leaving.end-performance.now()));
    return ()=>clearTimeout(timer);
  },[leaving,pending]);
  const previous=useRef(s.cursor);
  const undo=s.cursor<previous.current;
  useLayoutEffect(()=>{previous.current=s.cursor;},[s.cursor]);
  return <>
    <Progressbar className="position" progress={s.cursor/Math.max(1,s.total)}/>
    {s.current?<Card key={s.rev+":"+s.current.index+":"+attempt} m={screen} send={send} undo={undo}
      hold={ms=>setLeaving({screen,end:performance.now()+ms})}/>:<div className="empty enter">
      <Check size={54}/><h1>Всё просмотрено</h1>
      {!!s.marks.length && <Button rounded large onClick={()=>send("review")}>Проверить список ({s.marks.length})</Button>}
      {s.canUndo && <Button rounded tonal onClick={()=>send("undo")}>Отменить шаг</Button>}
      <Button rounded tonal onClick={()=>send("back")}>Выбрать другой месяц</Button>
      {!!s.total && <Button clear onClick={()=>send("restart")}>Посмотреть заново</Button>}
    </div>}
  </>;
}
