import { mount, signal, View } from "nsh";
import { Action } from "../ui/controls";
import { Viewer } from "../ui/viewer";
import { fixture } from "./fixture";
import type { Snapshot } from "../session";

function ViewerTest() {
  const source=fixture();
  const file=signal<Snapshot|null>(null);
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
      </View>
    }>{state=><Viewer source={source} rev={state().rev} item={state().current!}
      back={()=>file.set(null)} external={()=>{}} folder={()=>{}}/>}</If>
  </View>;
}
mount(ViewerTest);
