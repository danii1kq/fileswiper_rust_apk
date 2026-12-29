import { mount } from "nsh";
import { FileSwiper } from "../FileSwiper";
import { empty, type FileRow, type Snapshot, type Source } from "../session";

// Only the test entry imports this in-memory source.
const rows:FileRow[]=["Первый.jpg","Второй.mp4","Третий.pdf","Заметка.txt","Архив.zip"].map((name,index)=>({
  name,index,album:"Камера",family:index===0?"photo":index===1?"video":"document",
  month:["2026-01","2026-01","2025-12","2025-11","unknown"][index],size:String(20000000-index*2000000),canMark:index!==2,
}));
let queue=rows;
let view:Snapshot={...empty,count:rows.length,total:rows.length,device:true,current:rows[0]};
const image="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
const source:Source={
  async periods(){
    const files=rows.filter(r=>view.family==="all" || view.family===r.family);
    if (!files.length) return "[]";
    return JSON.stringify(["",...new Set(files.map(r=>r.month))].map(period=>{
      const list=files.filter(r=>!period || r.month===period);
      return {period,count:list.length,done:list.filter(r=>queue.slice(0,view.cursor).includes(r)).length,
        size:String(list.reduce((n,r)=>n+Number(r.size),0)),unknown:0};
    }));
  },
  async preview(){return null;},
  async playSelected(){return false;},
  async inspect(rev,index,page){
    if (index!==view.current?.index || rev!==view.rev) throw Error("stale");
    if (index===0) return JSON.stringify({kind:"image",data:image,pages:1});
    if (index===1) return JSON.stringify({kind:"video",data:"content://media/external/file/1",pages:1});
    if (index===2 && page<2) return JSON.stringify({kind:"pdf",data:image,pages:2});
    if (index===3) return JSON.stringify({kind:"text",data:"Текст заметки",pages:1,truncated:true});
    return null;
  },
  async run(rev,request) {
    if (request==="load") return JSON.stringify(view);
    if (rev!==view.rev) throw Error("stale");
    if (request.startsWith("folder:")) {
      if (!view.current || request!==`folder:${view.current.index}` || view.current.index===4) throw Error("unavailable");
      return JSON.stringify(view);
    }
    const cmd=JSON.parse(request);
    const next={...view,rev:rev+1};
    switch (cmd.action) {
      case "decide":
        if (cmd.index!==view.current?.index) throw Error("wrong card");
        if (cmd.verdict==="mark") next.marks=[...view.marks,rows[cmd.index]];
        next.current=queue[++next.cursor] ?? null;
        next.canUndo=true;
        break;
      case "undo":
        next.current=queue[--next.cursor];
        next.canUndo=next.cursor>0;
        next.marks=next.marks.filter(r=>r.index!==next.current?.index);
        break;
      case "keep": next.marks=next.marks.filter(r=>r.index!==cmd.index); break;
      case "confirm":
        if (JSON.stringify(cmd.indices)!==JSON.stringify(view.marks.map(r=>r.index))) throw Error("scope");
        next.confirmed=next.marks.length;
        next.failed=0;
        next.marks=[];
        break;
      case "order":
        if (cmd.family!==view.family || cmd.period!==view.period || cmd.sort!==view.sort) {
          queue=rows.filter(r=>(cmd.family==="all" || cmd.family===r.family) && (!cmd.period || r.month===cmd.period));
          if (cmd.sort==="oldest") queue.reverse();
          next.total=queue.length;
          next.cursor=0;
          next.canUndo=false;
          next.current=queue[0] ?? null;
        }
        next.period=cmd.period;
        next.family=cmd.family;
        next.sort=cmd.sort;
        break;
      default: throw Error("unexpected");
    }
    next.next=queue[next.cursor+1]?.index ?? null;
    view=next;
    return JSON.stringify(next);
  },
};
mount(()=><FileSwiper library={source}/>);
