import { empty, validFilter, orders, type Period, type Snapshot, type Source, type Verdict, type ViewerPage } from "./session";

export type Page = "months" | "options" | "deck" | "inspect" | "review" | "confirm" | "result";
export type Model = {
  page:Page; state:Snapshot; groups:Period[]; busy:boolean; notice:string;
  error:boolean; preview:string; nextPreview:string; loadingPreview:boolean; playing:boolean;
  inspected?:Snapshot["current"]; reviewScroll?:number;
  globalReview?:boolean; playerExit?:Verdict;
};
export type Command = {
  action:string; rev:number; index?:number; offset?:number; family?:string; sort?:string; period?:string;
};

export const initial:Model = {
  page:"months", state:empty, groups:[], busy:true, notice:"", error:false, preview:"", nextPreview:"", loadingPreview:false, playing:false,
};

// Lives in NSH. The embedded page can request UI actions, never a raw library
// command, file path, URI or a set of files to trash.
export function controller(source:Source, publish:(m:Model)=>void, announce:(text:string)=>void, playerDuration=()=>0) {
  let model={...initial,busy:false};
  let fromTray:Page="months", background=false, reload=false, previewId=0;
  const update=(patch:Partial<Model>)=>{
    model={...model,...patch};
    if (!background) publish(model);
  };
  function preview() {
    const {page,state}=model;
    const item=state.current, id=++previewId;
    if (page!=="deck" || !item || background) return;
    const cached=model.preview;
    update({loadingPreview:!cached});
    const load=async()=>{
      if (item.family==="photo") {
        try {
          const raw=await source.inspect(state.rev,item.index,0);
          const image:ViewerPage|null=raw ? JSON.parse(raw) : null;
          if (image?.kind==="image" && image.data.startsWith("data:image/")) return image.data;
        } catch { /* Large or unsupported originals can still have a cached thumbnail. */ }
      }
      if (cached) return cached;
      if (previewId===id) return source.preview(state.rev,item.index);
    };
    load().catch(()=>"").then(async data=>{
      if (previewId!==id) return;
      update({preview:data??"",loadingPreview:false});
      // One bounded thumbnail, after the active file. Never inspect a second original.
      if (state.next===null || (state.nextFamily!=="photo" && state.nextFamily!=="video")) return;
      const next=await source.preview(state.rev,state.next).catch(()=>"");
      if (previewId===id && next?.startsWith("data:image/")) update({nextPreview:next});
    });
  }
  function go(page:Page) {
    if (model.busy) return;
    if (model.page==="review" && (page==="months" || page==="deck")) update({state:{...model.state,marks:[]}});
    update({page,inspected:page==="inspect"?model.inspected:null,notice:"",preview:"",nextPreview:"",loadingPreview:false,playing:false});
    if (page==="months") void periods();
    preview();
  }
  function back() {
    const {page,busy,error}=model;
    if (busy) return true;
    if (model.playing) { go("deck"); return true; }
    if (error) { void run("load"); return true; }
    if (page==="months") return false;
    go(page==="confirm"?"review":page==="review"?fromTray:page==="inspect"?(model.inspected?"review":"deck"):"months");
    return true;
  }

  async function run(command:string|object, page:Page="months", playerExit?:Verdict) {
    if (model.busy) return;
    const raw=typeof command==="string"?command:JSON.stringify(command);
    // A failed folder launch leaves the current card and its in-flight read intact.
    // A successful launch refreshes the snapshot and invalidates it in preview().
    if (!raw.startsWith("folder:")) ++previewId;
    const ms=playerExit?playerDuration():0;
    update({busy:true,error:false,notice:"",playing:ms>0,playerExit});
    try {
      const saving=source.run(model.state.rev,raw);
      const rawState=ms?(await Promise.all([saving,new Promise<void>(done=>setTimeout(done,ms))]))[0]:await saving;
      let state:Snapshot=JSON.parse(rawState);
      if (!state.device && !state.count) page="months";
      if (page==="inspect" && !state.current) page="deck";
      const decided=typeof command==="object" && "verdict" in command;
      const finishedMonth=decided && state.period!=="" && !state.current && state.scopeCount>0;
      let globalReview=model.globalReview??false;
      const interrupted=state.interrupted;
      if (page==="deck" && finishedMonth) {
        fromTray="deck";
        globalReview=false;
        page="review";
      }
      if (page==="review" && (finishedMonth || (typeof command==="string" && !state.reviewOpen))) {
        state=JSON.parse(await source.run(state.rev,JSON.stringify({action:"review",global:globalReview})));
      }
      if (page==="review" && !(globalReview?state.markCount:state.scopeCount)) page=fromTray;
      let notice="";
      if (command==="request" && !state.device) notice="Доступ не выдан. Разрешите его в настройках Android.";
      if (interrupted) notice="Проверьте список. Прерванная операция не повторялась.";
      const advance=page==="deck" && decided
        && state.current?.index===model.state.next;
      update({state,page,inspected:null,globalReview,notice,preview:advance?model.nextPreview:"",nextPreview:"",loadingPreview:false,playing:false,playerExit:undefined});
      if (page==="months" || page==="options") await periods();
      if (state.confirmed!==undefined) announce(`В корзине: ${state.confirmed}. Без подтверждения: ${state.failed}.`);
      if (decided)
        announce(command.verdict==="mark"?"К удалению: "+state.scopeCount:command.verdict==="keep"?"Оставлено":"Пропущено");
      preview();
    } catch {
      if (page==="result") {
        // A failed reply may follow a system write. Reconcile once, never replay.
        try {
          let state:Snapshot=JSON.parse(await source.run(model.state.rev,"load"));
          state=JSON.parse(await source.run(state.rev,JSON.stringify({action:"review",global:!!model.globalReview})));
          update({state,page:"review",notice:"Список изменился. Проверьте его ещё раз."});
          return;
        } catch { /* Show the reload action below. */ }
      }
      const notice=raw.startsWith("folder:")?"Не удалось открыть папку. Проверьте доступ к файлу и наличие проводника.":
        raw.startsWith("viewer:")?"Нет доступа к файлу или подходящего приложения.":
        raw==="request"?"Не удалось открыть разрешения. Проверьте настройки Android.":
        raw==="pick"?"Не удалось прочитать файлы. Выберите до 200 файлов за раз.":"";
      update({notice,error:!notice,playing:false,playerExit:undefined});
    } finally {
      update({busy:false});
      if (reload && !background) resume();
    }
  }
  async function periods() {
    const rev=model.state.rev;
    try {
      const groups:Period[]=JSON.parse(await source.periods(rev));
      if (model.state.rev===rev) update({groups});
    } catch {
      if (model.state.rev===rev) update({groups:[],notice:"Не удалось загрузить месяцы. Обновите список."});
    }
  }
  function folder() {
    const file=model.inspected??model.state.current;
    if (file) return run("folder:"+file.index,model.inspected?"review":model.page);
  }
  async function playManual(rev:number,index:number) {
    update({busy:true,notice:""});
    try {
      if (!await source.playSelected(rev,index)) throw Error("unsupported");
    } catch {
      update({notice:"Не удалось запустить плеер. Откройте файл через меню просмотра."});
    } finally {
      update({busy:false});
      if (reload && !background) resume();
    }
  }
  function resume() {
    background=false;
    if (model.busy) { reload=true; return; }
    reload=false;
    const page=model.page;
    return run("load",page==="confirm" || !!model.inspected?"review":page==="result"?"months":page);
  }
  function receive(c:Command) {
    const {page,state,busy}=model;
    if (!c || background || busy || c.rev!==state.rev || page==="inspect" || page==="confirm") return;
    const home=page==="months" || page==="options";
    if (c.action==="back") return back();
    if (c.action==="load" && (home || page==="result" || model.error)) return run("load");
    if ((home || model.error) && (c.action==="request" || c.action==="pick")) return run(c.action);
    if (home && c.action==="disconnect" && !state.device) return run("disconnect");
    if (home && c.action==="options") return go("options");
    if (home && c.action==="filter" && typeof c.family==="string" && typeof c.sort==="string" &&
        validFilter(c.family) && Object.hasOwn(orders,c.sort))
      return run({action:"filter",family:c.family,sort:c.sort});
    if (page==="months" && c.action==="resume" && state.resume)
      return run({action:"resume"},"deck");
    if (page==="months" && c.action==="open" && model.groups.some(g=>g.period===c.period))
      return run({action:"order",family:state.family,sort:state.sort,period:c.period},"deck");
    if ((home || page==="deck") && c.action==="review" && (home?state.markCount:state.scopeCount)) {
      fromTray=home?"months":"deck";
      update({globalReview:home,reviewScroll:0});
      return run({action:"review",global:home},"review");
    }
    if (c.action==="nextBatch" && (page==="result" || (page==="review" && !state.marks.length))
        && (model.globalReview?state.markCount:state.scopeCount))
      {
        update({reviewScroll:0});
        return run({action:"review",global:!!model.globalReview},"review");
      }
    if (page==="review" && state.marks.length) {
      const offset=Number.isFinite(c.offset)?Math.max(0,Math.min(100000,c.offset!)):0;
      if (c.action==="continue") {
        update({reviewScroll:offset});
        return go("confirm");
      }
      if (c.action==="inspect") {
        const inspected=state.marks.find(r=>r.index===c.index);
        if (inspected) {
          update({reviewScroll:offset,inspected});
          go("inspect");
        }
        return;
      }
      if (c.action==="unmark" && state.marks.some(r=>r.index===c.index))
        return run({action:"keep",index:c.index},"review");
    }
    if (page!=="deck") return;
    if (c.action==="restart" && !state.current && state.total>state.scopeCount) return run({action:"restart"},"deck");
    if (c.action==="undo" && state.canUndo) return run({action:"undo"},"deck");
    const item=state.current;
    if (!item || item.index!==c.index) return;
    if (c.action==="play" && (item.family==="audio" || item.family==="video")) {
      if (!state.device) return playManual(state.rev,item.index);
      ++previewId;
      return update({playing:true,loadingPreview:false,notice:""});
    }
    if (c.action==="inspect") return go("inspect");
    if (c.action==="folder") return folder();
    if (c.action==="keep" || c.action==="skip" || (c.action==="mark" && item.canMark))
      return run({action:"decide",index:item.index,verdict:c.action},"deck",model.playing?c.action:undefined);
  }
  function eligible(c:Command) {
    return !background && !model.busy && model.page==="months" && c.rev===model.state.rev;
  }

  async function cover(c:Command) {
    if (model.page==="review" && c.index!==undefined) {
      const visible=()=>!background && !model.busy && model.page==="review" && c.rev===model.state.rev;
      const row=model.state.marks.find(r=>r.index===c.index);
      if (!visible() || !row || (row.family!=="photo" && row.family!=="video")) return "";
      const data=await source.preview(c.rev,row.index).catch(()=>"");
      return visible() && data?.startsWith("data:image/")?data:"";
    }
    if (!eligible(c) || !c.period) return "";
    const group=model.groups.find(g=>g.period===c.period);
    if (!group) return "";
    for (const index of group.covers) {
      const image=await source.preview(c.rev,index).catch(()=>"");
      if (!eligible(c)) break;
      if (image?.startsWith("data:image/")) return image;
    }
    return "";
  }

  return {
    receive, resume, folder, back, cover,
    pause(){background=true; previewId++;},
    external(){
      const file=model.inspected??model.state.current;
      if (model.page==="inspect" && file) return run("viewer:"+file.index,model.inspected?"review":"deck");
    },
    confirm(){
      if (!background && model.page==="confirm" && model.state.marks.length)
        return run({action:"confirm",indices:model.state.marks.map(r=>r.index)},"result");
    },
  };
}
