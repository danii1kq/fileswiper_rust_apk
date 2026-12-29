import { Button } from "nsh/base";
import { Image, reduceMotion, Scroll, signal, Text, View, windowSize, type GestureResponderEvent } from "nsh";
import { families, size, swipe, title, type FileRow, type Verdict } from "../session";
import { Action, duration, motion, Note } from "./controls";
import { Sample } from "./samples";

export function Preview(p: {item:FileRow; sample:boolean; content:string; zoom?:boolean; inspect?:boolean}) {
  return <View class="flex-1 min-h-32 rounded-[20px] bg-card overflow-hidden justify-center items-center">
    <If when={p.sample} else={
      <If when={p.content.startsWith("data:image/")} else={
        <View class="gap-2 p-4">
          <Text class="text-xl font-semibold text-foreground">{families[p.item.family]}</Text>
          <If when={p.inspect && p.content} else={
            <Text class="text-sm text-muted-foreground" style={{numberOfLines:5}}>{p.content || "Миниатюра недоступна"}</Text>
          }>
            <Scroll class="flex-1"><Note text={p.content}/></Scroll>
          </If>
        </View>
      }>
        <Image src={p.content} class="w-full flex-1" style={{objectFit:p.zoom?"cover":"contain"}}
          fadeDuration={duration(motion.fade)}/>
      </If>
    }>
      <Sample index={p.item.index} family={p.item.family}/>
    </If>
  </View>;
}

export function Deck(p: {
  item:FileRow; sample:boolean; content:string; busy:boolean; canUndo:boolean;
  inspect:()=>void; decide:(v:Verdict)=>Promise<boolean>; undo:()=>void;
}) {
  const offset = signal(0), dragging = signal(false), armed = signal<Verdict|null>(null);
  const exiting = signal(false);
  const instant = signal(false);
  let width = 0, start: {x:number;y:number;id:number;index:number}|undefined;
  function cancel() {
    start = undefined;
    dragging.set(false);
    offset.set(0);
    armed.set(null);
  }
  async function commit(v:Verdict) {
    if (p.busy || exiting() || (v==="mark" && !p.item.canMark)) return;
    exiting.set(true);
    dragging.set(false);
    armed.set(null);
    start = undefined;
    offset.set(v==="skip" ? 0 : (v==="mark" ? -1 : 1) * (width+40));
    const saved = await p.decide(v);
    instant.set(saved);
    exiting.set(false);
    cancel();
    if (saved) requestAnimationFrame(()=>instant.set(false));
  }
  function move(e: GestureResponderEvent, release: boolean) {
    if (!start || e.identifier!==start.id || e.touches.length>1 || p.item.index!==start.index) {
      cancel();
      return;
    }
    const dx = e.pageX-start.x, dy = e.pageY-start.y;
    if (Math.abs(dy)>12 && Math.abs(dx)<=1.4*Math.abs(dy)) return cancel();
    if (Math.abs(dx)<12) {
      if (release) cancel();
      else { offset.set(0); armed.set(null); }
      return;
    }
    const action = swipe(dx,dy,width);
    if (dx<0 && !p.item.canMark) return cancel();
    if (release) {
      if (action) void commit(action);
      else cancel();
      return;
    }
    dragging.set(true);
    offset.set(dx);
    armed.set(action);
  }
  return <View class="flex-1 gap-2" style={{flexDirection:windowSize().height<500 && windowSize().width>500?"row":"column"}}>
    <View class="flex-1 min-h-32 overflow-hidden" testID="card"
      onLayout={e=>{ if (start) cancel(); width=e.bounds.size.width; }}
      onTouchStart={e=>{
        if (e.touches.length>1 || start || p.busy || exiting() || e.pageX<20 || e.pageX>windowSize().width-20) return cancel();
        start={x:e.pageX,y:e.pageY,id:e.identifier,index:p.item.index};
      }}
      onTouchMove={e=>move(e,false)} onTouchEnd={e=>move(e,true)} onTouchCancel={cancel}>
      <View class="flex-1" style={{
        transform:[{translateX:offset()},{rotate:`${reduceMotion()?0:Math.min(4,Math.max(-4,offset()/36))}deg`}],
        transitionProperty:"transform",transitionDuration:dragging() || instant()?0:duration(motion.exit),
      }}>
        <Button class="flex-1" accessibilityLabel={`Подробнее: ${p.item.name}`} onPress={()=>{
          if (!dragging() && !exiting() && !p.busy) p.inspect();
        }}>
          <Preview item={p.item} sample={p.sample} content={p.content}/>
        </Button>
      </View>
      <If when={armed()}>
        <View class="absolute top-4 self-center rounded-2xl bg-card p-3">
          <Text class="text-lg font-semibold text-foreground">{armed()==="mark"?"Отметить":"Оставить"}</Text>
        </View>
      </If>
    </View>
    <View class="gap-2" style={{maxWidth:windowSize().height<500?320:"100%"}}>
      <Button onPress={p.inspect} class="min-h-12 justify-center" accessibilityLabel="Подробнее">
        <Text class="text-xl font-semibold text-foreground" style={{numberOfLines:1,textOverflow:"ellipsis-middle"}}>{p.item.name}</Text>
        <Note text={`${title(p.item.month,[])} · ${p.item.album} · ${size(p.item.size)}`}/>
      </Button>
      <If when={!p.item.canMark}><Note text="Только просмотр. Изменения доступны в приложении источника."/></If>
      <View class="flex-row gap-2">
        <Action grow icon="mark" label="Отметить" tone="mark" disabled={p.busy || !p.item.canMark} press={()=>void commit("mark")}/>
        <Action grow icon="undo" label="Назад на шаг" disabled={p.busy || !p.canUndo} press={p.undo}/>
        <Action grow icon="keep" label="Оставить" tone="keep" disabled={p.busy} press={()=>void commit("keep")}/>
      </View>
      <Action label="Пропустить" tone="plain" disabled={p.busy} press={()=>void commit("skip")}/>
    </View>
  </View>;
}
