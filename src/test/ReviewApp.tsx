import { mount } from "nsh";
import { FileSwiper } from "../FileSwiper";
import { empty, type FileRow, type Snapshot, type Source } from "../session";

// Only the test entry imports this in-memory source.
const rows:FileRow[]=["Первый.jpg","Второй.mp4","Третий.pdf"].map((name,index)=>({
  name,index,album:"Камера",family:index===0?"photo":index===1?"video":"document",
  month:"2026-01",size:String(20000000-index*2000000),canMark:index!==2,
}));
let view:Snapshot={...empty,count:3,total:3,device:true,current:rows[0]};
const source:Source={
  async preview(){return null;},
  async run(rev,request) {
    if (request==="load") return JSON.stringify(view);
    if (rev!==view.rev) throw Error("stale");
    const cmd=JSON.parse(request);
    const next={...view,rev:rev+1};
    switch (cmd.action) {
      case "decide":
        if (cmd.index!==view.current?.index) throw Error("wrong card");
        if (cmd.verdict==="mark") next.marks=[...view.marks,rows[cmd.index]];
        next.current=rows[++next.cursor] ?? null;
        next.canUndo=true;
        break;
      case "undo":
        next.current=rows[--next.cursor];
        next.canUndo=next.cursor>0;
        next.marks=next.marks.filter(r=>r.index!==next.cursor);
        break;
      case "keep": next.marks=next.marks.filter(r=>r.index!==cmd.index); break;
      case "confirm":
        if (JSON.stringify(cmd.indices)!==JSON.stringify(view.marks.map(r=>r.index))) throw Error("scope");
        next.confirmed=next.marks.length;
        next.failed=0;
        next.marks=[];
        break;
      case "order":
        next.family=cmd.family;
        next.sort=cmd.sort;
        if (cmd.family==="video") next.current=rows[1];
        break;
      default: throw Error("unexpected");
    }
    view=next;
    return JSON.stringify(next);
  },
};
mount(()=><FileSwiper library={source}/>);
