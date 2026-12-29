import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { Button, Preloader, Progressbar } from "konsta/react";
import { AudioLines, Check, Clapperboard, Expand, FileText, FolderOpen, Image, SkipForward, Trash2, Undo2 } from "lucide-react";
import { families, location, size, swipe, type Verdict } from "../src/session";
import type { Screen, Send } from "./main";

type Props={m:Screen; send:Send};
const types={photo:Image,video:Clapperboard,audio:AudioLines,document:FileText};
const labels={mark:"Убрать",skip:"Пропуск",keep:"Оставить"};

function Card({m,send,undo}:Props & {undo:boolean}) {
  const restored=useRef(undo);
  const s=m.state, item=s.current!, Icon=types[item.family];
  const stage=useRef<HTMLButtonElement>(null);
  const start=useRef<{id:number;x:number;y:number}|null>(null);
  const moved=useRef(false), locked=useRef(false);
  const [exiting,setExiting]=useState(false);
  const [hint,setHint]=useState<Verdict|null>(null);
  const left=item.canMark?"mark":"skip";
  const action=(name:string)=>send(name,{index:item.index});

  function settle() {
    start.current=null;
    setHint(null);
    if (stage.current) {
      stage.current.style.transition="";
      stage.current.style.transform="";
    }
  }
  async function commit(v:Verdict) {
    if (locked.current || m.busy || (v==="mark" && s.marks.length>=100)) return;
    locked.current=true;
    setExiting(true);
    start.current=null;
    const card=stage.current!;
    const side=v==="keep"?1:-1;
    setHint(v);
    if (!m.reduced) {
      const anim=card.animate([
        {transform:card.style.transform||"none"},
        {transform:`translateX(${side*118}%) rotate(${side*8}deg)`,opacity:0}
      ],{duration:185,easing:"cubic-bezier(.35,0,.75,.4)",fill:"forwards"});
      try {await anim.finished;} catch {return;}
      if (!card.isConnected) return;
    }
    action(v);
  }
  function down(e:PointerEvent<HTMLButtonElement>) {
    if (locked.current || m.busy || !e.isPrimary || e.button!==0 || e.clientX<20 || e.clientX>window.innerWidth-20) return;
    moved.current=false;
    start.current={id:e.pointerId,x:e.clientX,y:e.clientY};
    e.currentTarget.setPointerCapture(e.pointerId);
  }
  function move(e:PointerEvent<HTMLButtonElement>,release=false) {
    const pos=start.current;
    if (!pos || e.pointerId!==pos.id) return;
    const dx=e.clientX-pos.x, dy=e.clientY-pos.y;
    if (Math.abs(dx)>10 || Math.abs(dy)>10) moved.current=true;
    if (!moved.current) {if (release) settle();return;}
    if (Math.abs(dy)>12 && Math.abs(dx)<=1.4*Math.abs(dy)) return settle();
    const card=e.currentTarget;
    const verdict=swipe(dx,dy,card.clientWidth);
    const v=verdict==="mark"?left:verdict;
    if (release) { if (v) void commit(v); else settle(); return; }
    card.style.transition="none";
    card.style.transform=`translateX(${dx}px) rotate(${m.reduced?0:Math.max(-5,Math.min(5,dx/28))}deg)`;
    setHint(v);
  }
  return <div className={restored.current?"deck restored":"deck"}>
    <div className="stage" data-action={hint}>
      <button className="preview" ref={stage} aria-label={"Просмотреть: "+item.name}
        onPointerDown={down} onPointerMove={e=>move(e)} onPointerUp={e=>move(e,true)}
        onPointerCancel={settle} onClick={e=>{if(!locked.current && (!moved.current || !e.detail)) action("inspect");}}>
        {m.preview.startsWith("data:image/")?<>
          <img draggable={false} className="ambient" alt="" src={m.preview}/>
          <img draggable={false} alt="" src={m.preview}/>
        </>:
          m.preview?<span className="text-preview">{m.preview}</span>:
          m.loadingPreview?<Preloader/>:<span className="placeholder"><Icon size={68} strokeWidth={1.4}/>
            {item.name.includes(".")?item.name.split(".").pop()!.slice(0,10).toUpperCase():families[item.family]}
          </span>}
        <span className="zoom"><Expand size={18}/></span>
      </button>
      {hint && <span className="hint">{hint==="mark"?"К удалению":labels[hint]}</span>}
    </div>
    <div className="rail" inert={exiting}>
      <div className="metadata">
        <button aria-label="Просмотреть файл" onClick={()=>action("inspect")}><b>{item.name}</b>
          <span>{size(item.size)} · {location(item)}</span></button>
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
  const s=m.state;
  const previous=useRef(s.cursor);
  const undo=s.cursor<previous.current;
  useLayoutEffect(()=>{previous.current=s.cursor;},[s.cursor]);
  return <>
    <Progressbar className="position" progress={s.cursor/Math.max(1,s.total)}/>
    {s.current?<Card key={s.rev+":"+s.current.index} m={m} send={send} undo={undo}/>:<div className="empty enter">
      <Check size={54}/><h1>Всё просмотрено</h1>
      {!!s.marks.length && <Button rounded large onClick={()=>send("review")}>Проверить список ({s.marks.length})</Button>}
      {s.canUndo && <Button rounded tonal onClick={()=>send("undo")}>Отменить шаг</Button>}
      <Button rounded tonal onClick={()=>send("back")}>Выбрать другой месяц</Button>
      {!!s.total && <Button clear onClick={()=>send("restart")}>Посмотреть заново</Button>}
    </div>}
  </>;
}
