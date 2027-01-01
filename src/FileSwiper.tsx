import { announce, colorScheme, effect, fontScale, lifecycle, List, reduceMotion, signal, Text, View, WebView } from "nsh";
import { BackHandler } from "nsh/mobile";
import html from "../web/generated";
import { controller, initial, type Command, type Model } from "./controller";
import { fileDate, fileInfo, swipeDuration, totalSize, type Source } from "./session";
import { Action, Heading, Note, Title } from "./ui/controls";
import { Viewer } from "./ui/viewer";
import { InlinePlayer } from "./ui/InlinePlayer";
import { windowSize } from "nsh";

function Surface(p:{model:Model; app:ReturnType<typeof controller>; source:Source}) {
  let web:{postMessage(data:string):void}|undefined;
  const ready=signal(0), failed=signal(false);
  const waiting=new Map<string,Command>();
  let decoding=false;
  async function pump() {
    if (decoding) return;
    decoding=true;
    try {
      while (waiting.size && lifecycle()==="active") {
        const [period,request]=waiting.entries().next().value!;
        waiting.delete(period);
        const image=await p.app.cover(request);
        if (request.rev===p.model.state.rev && lifecycle()==="active")
          web?.postMessage(JSON.stringify({cover:true,period,index:request.index,rev:request.rev,image}));
      }
    } finally { decoding=false; }
  }
  function message(raw:string) {
    if (raw==="ready") { ready.set(ready()+1); return; }
    if (!ready() || raw.length>512 || lifecycle()!=="active") return;
    let command:Command;
    try { command=JSON.parse(raw); } catch { return; }
    if (!command) return;
    if (command.action==="cover" || command.action==="unload") {
      const key=command.index===undefined?command.period:"file:"+command.index;
      if (!key || command.rev!==p.model.state.rev) return;
      if (command.action==="unload") waiting.delete(key);
      else if (waiting.size<32) {
        waiting.set(key,command);
        void pump();
      }
    } else void p.app.receive(command);
  }
  let sentPreview="", sentNext="", sentReady=0;
  effect(()=>{
    if (!ready() || !web) return;
    const m=p.model;
    // Only send the metadata needed by this screen. Large previews stay out
    // of the library and review list, and URIs never enter the web layer.
    const deck=m.page==="deck";
    const home=m.page==="months" || m.page==="options";
    const preview=deck?m.preview:"";
    const nextPreview=deck?m.nextPreview:"";
    const samePage=sentReady===ready();
    web.postMessage(JSON.stringify({
      ...m, groups:home?m.groups:[], preview:samePage && preview===sentPreview?undefined:preview,
      nextPreview:samePage && nextPreview===sentNext?undefined:nextPreview,
      state:{...m.state,marks:m.page==="review"?m.state.marks:[],current:deck?m.state.current:null},
      dark:colorScheme()==="dark", reduced:reduceMotion(), font:fontScale(),
    }));
    sentPreview=preview;
    sentNext=nextPreview;
    sentReady=ready();
  });
  const wide=()=>p.model.playing && windowSize().width>windowSize().height;
  const act=(action:string)=>void p.app.receive({action,index:p.model.state.current?.index,rev:p.model.state.rev});
  return <If when={!failed()} else={
    <View class="flex-1 justify-center px-5 gap-4">
      <Title text="Не удалось открыть интерфейс"/>
      <Note text="Проверьте, включён ли Android System WebView."/>
      <Action label="Повторить" tone="primary" press={()=>{ready.set(0); failed.set(false);}}/>
    </View>
  }>
    <View class={wide()?"flex-1 flex-row":"flex-1"}>
      <If when={p.model.playing?p.model.state.current:null}>{file=>
        <InlinePlayer source={p.source} item={file()} rev={p.model.state.rev} exit={p.model.playerExit}
          position={`${p.model.state.cursor+1} из ${p.model.state.total}`}
          close={p.app.back} inspect={()=>act("inspect")} decide={act}/>
      }</If>
      <View style={p.model.playing?(wide()?{width:windowSize().width*.45}:{height:155+Math.max(0,fontScale()-1)*60}):{flex:1}}>
        <WebView ref={node=>{web=node;}} class="flex-1" html={html} allowNavigation={[]} incognito
          onError={()=>failed.set(true)}
          onMessage={event=>message(event.data)}/>
      </View>
    </View>
  </If>;
}

export function FileSwiper(p:{library:Source}) {
  const model=signal<Model>(initial);
  const app=controller(p.library,m=>model.set(m),announce,()=>reduceMotion()?0:swipeDuration());
  BackHandler.on("press",app.back);
  effect(()=>{
    if (lifecycle()==="active") queueMicrotask(()=>{if (lifecycle()==="active") void app.resume();});
    else app.pause();
  });
  const native=()=>!model().error && (model().page==="confirm" || model().page==="inspect");
  const state=()=>model().state;
  return <View class="flex-1 bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]">
    <If when={lifecycle()==="active"}>
      <If when={native()} else={<Surface model={model()} app={app} source={p.library}/>}>
        <View class="flex-1 px-4">
          <If when={model().notice}><Note text={model().notice}/></If>
          <If when={model().page==="inspect" ? (model().inspected??state().current) : null}>{item=>
            <Viewer source={p.library} rev={state().rev} item={item()} back={app.back}
              folder={()=>void app.folder()} external={()=>void app.external()}/>
          }</If>
          <If when={model().page==="confirm"}>
            <Heading text="Переместить в корзину?" back={app.back} busy={model().busy}/>
            <View class="gap-2 py-3">
              <Title large text={totalSize(state().marks)}/>
              <Note text={`Файлов: ${state().marks.length}. Место освободится после очистки корзины. Android может очистить её автоматически.`}/>
            </View>
            <List class="flex-1" each={state().marks} keyExtractor={r=>String(r.index)}>
              {row=><View class="py-3 gap-1 border-b border-border">
                <Text class="text-base text-foreground">{row().name}</Text>
                <Note text={fileDate(row()).detail}/>
                <Note text={fileInfo(row())}/>
              </View>}
            </List>
            <Action label={model().busy?"Перемещаем…":"Переместить в корзину"} tone="danger" disabled={model().busy || !state().marks.length}
              press={()=>void app.confirm()}/>
            <Action label="Отмена" tone="plain" disabled={model().busy} press={app.back}/>
          </If>
        </View>
      </If>
    </If>
  </View>;
}
