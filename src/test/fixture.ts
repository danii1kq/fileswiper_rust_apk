import { empty, includesType, type FileRow, type Snapshot, type Source } from "../session";

export function fixture(extra:FileRow[]=[]): Source {
const rows:FileRow[]=["Первый.jpg","Второй.mp4","Третий.pdf","Заметка.txt","Архив.zip"].map((name,index)=>({
  name,index,album:"Камера",family:index===0?"photo":index===1?"video":"document",
  date:index===4?null:{local:["2026-01-01T08:42:17","2026-01-15T17:30:06","2025-12-03T12:00:05","2025-11-24T00:00:00"][index],
    source:index<2?"taken":index===2?"modified":"added"},
  month:["2026-01","2026-01","2025-12","2025-11","unknown"][index],size:String(20000000-index*2000000),canMark:index!==2,
}));
rows.push(...extra);
let queue=rows;
const decisions=new Map<number,string>();
let history:FileRow[]=[];
let view:Snapshot={...empty,count:rows.length,total:rows.length,device:true,current:rows[0]};
const image="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
return {
  async periods(){
    const files=rows.filter(r=>view.family==="all" || includesType(view.family,r.family));
    if (!files.length) return "[]";
    return JSON.stringify(["",...new Set(files.map(r=>r.month))].map(period=>{
      const list=files.filter(r=>!period || r.month===period);
      return {period,covers:list.filter(r=>r.family==="photo" || r.family==="video").map(r=>r.index),count:list.length,done:list.filter(r=>decisions.has(r.index)).length,
        size:String(list.reduce((n,r)=>n+Number(r.size),0)),unknown:0};
    }));
  },
  async preview(){return null;},
  async playSelected(){return false;},
  async inspect(rev,index,page){
    if ((index!==view.current?.index && !view.marks.some(r=>r.index===index)) || rev!==view.rev) throw Error("stale");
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
    const next={...view,rev:rev+1,marks:[] as FileRow[]};
    const marked=(r:FileRow)=>decisions.get(r.index)==="mark";
    const filter=cmd.action==="filter";
    if (filter) {cmd.action="order";cmd.period="";}
    if (cmd.action==="resume" && view.resume) Object.assign(cmd,view.resume,{action:"order"});
    switch (cmd.action) {
      case "review":
        next.marks=(cmd.global?rows:queue).filter(marked).slice(0,100);
        break;
      case "decide":
        if (cmd.index!==view.current?.index) throw Error("wrong card");
        history.push(rows[cmd.index]);
        decisions.set(cmd.index,cmd.verdict);
        break;
      case "undo":
        decisions.delete(history.pop()!.index);
        break;
      case "restart":
        for (const r of queue) if(decisions.get(r.index)!=="mark") decisions.delete(r.index);
        history=[];
        break;
      case "keep": decisions.set(cmd.index,"keep"); next.marks=view.marks.filter(r=>r.index!==cmd.index); break;
      case "confirm":
        if (JSON.stringify(cmd.indices)!==JSON.stringify(view.marks.map(r=>r.index))) throw Error("scope");
        next.confirmed=view.marks.length;
        for (const item of view.marks) decisions.set(item.index,"trashed");
        next.failed=0;
        next.marks=[];
        break;
      case "order":
        if (cmd.family!==view.family || cmd.period!==view.period || cmd.sort!==view.sort) {
          queue=rows.filter(r=>(cmd.family==="all" || includesType(cmd.family,r.family)) && (!cmd.period || r.month===cmd.period));
          if (cmd.sort==="newest" || cmd.sort==="shuffle") queue.reverse();
          history=[];
          next.total=queue.length;
          next.cursor=0;
          next.canUndo=false;
          next.undoVerdict=null;
          next.current=queue[0] ?? null;
        }
        next.period=cmd.period;
        next.family=cmd.family;
        next.sort=cmd.sort;
        break;
      default: throw Error("unexpected");
    }
    const remaining=queue.filter(r=>!decisions.has(r.index));
    next.cursor=queue.length-remaining.length;
    next.current=remaining[0] ?? null;
    next.next=remaining[1]?.index ?? null;
    next.nextFamily=remaining[1]?.family ?? null;
    const previous=history[history.length-1];
    next.canUndo=!!previous;
    next.undoVerdict=previous?(decisions.get(previous.index)==="mark"?"mark":"keep"):null;
    if (!filter && ["order","decide","undo","restart"].includes(cmd.action)) {
      next.resume=remaining.length?{family:next.family,period:next.period,sort:next.sort,remaining:remaining.length}:null;
    }
    next.markCount=rows.filter(marked).length;
    next.scopeCount=queue.filter(marked).length;
    view=next;
    return JSON.stringify(next);
  },
};
}
