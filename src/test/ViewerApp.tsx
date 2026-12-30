import { mount, signal, View } from "nsh";
import { Action } from "../ui/controls";
import { Viewer } from "../ui/viewer";
import { InlinePlayer } from "../ui/InlinePlayer";
import { fixture } from "./fixture";
import type { Snapshot } from "../session";

function ViewerTest() {
  const source=fixture();
  const file=signal<Snapshot|null>(null);
  const inline=signal(false);
  async function select(period:string, family:string) {
    const raw=await source.run(0,JSON.stringify({action:"order",family,sort:"largest",period}));
    file.set(JSON.parse(raw));
  }
  return <View class="flex-1">
    <If when={file()} else={
      <View>
        <Action label="Фото" press={()=>void select("","photo")}/>
        <Action label="Видео" press={()=>void select("","video")}/>
        <Action label="PDF" press={()=>void select("2025-12","all")}/>
        <Action label="Текст" press={()=>void select("2025-11","all")}/>
        <Action label="Архив" press={()=>void select("unknown","all")}/>
        <Action label="Плеер" press={()=>{inline.set(true);void select("","video");}}/>
      </View>
    }>{state=><If when={inline()} else={
      <Viewer source={source} rev={state().rev} item={state().current!}
        back={()=>file.set(null)} external={()=>{}} folder={()=>{}}/>
    }>
      <InlinePlayer source={source} item={state().current!} rev={state().rev} position="1 из 3"
        close={()=>file.set(null)} inspect={()=>{}} decide={()=>{}}/>
    </If>}</If>
  </View>;
}
mount(ViewerTest);
