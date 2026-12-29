import { Button } from "nsh/base";
import { fontScale, Image, reduceMotion, Scroll, signal, Text, View, windowSize, type GestureResponderEvent } from "nsh";
import { families, size, swipe, location, type FileRow, type Verdict } from "../session";
import { Action, duration, Icon, motion, Note, Title } from "./controls";

export function Preview(p: {item:FileRow; content:string; loading:boolean; zoom?:boolean; inspect?:boolean}) {
  const extension=()=>p.item.name.includes(".") ? p.item.name.split(".").pop()!.slice(0,9).toUpperCase() : families[p.item.family];
  return <View class="flex-1 min-h-24 rounded-[24px] bg-stage overflow-hidden justify-center items-center">
    <If when={p.content.startsWith("data:image/")} else={
      <If when={p.content} else={
        <View class="items-center justify-center gap-3 p-3">
          <Icon large name={p.item.family==="audio"?"audio":"sheet"} ink="primary"/>
          <Title text={extension()}/>
          <Note single text={p.loading?"Загружаем…":size(p.item.size)}/>
        </View>
      }>
        <View class="w-full flex-1 p-5 bg-card">
          <If when={p.inspect} else={
            <Text class="text-base text-foreground" style={{numberOfLines:10}}>{p.content}</Text>
          }>
            <Scroll class="flex-1"><Text class="text-base text-foreground">{p.content}</Text></Scroll>
          </If>
        </View>
      </If>
    }>
      <Image src={p.content} class="w-full flex-1" style={{objectFit:p.zoom?"cover":"contain"}}
        fadeDuration={duration(motion.fade)}/>
    </If>
  </View>;
}

export function Deck(p: {
  item:FileRow; content:string; loading:boolean; busy:boolean; canUndo:boolean; full:boolean;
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
    if (p.busy || exiting() || (v==="mark" && (!p.item.canMark || p.full))) return;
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
    if (dx<0 && p.full) return cancel();
    if (release) {
      if (action) void commit(action==="mark" && !p.item.canMark?"skip":action);
      else cancel();
      return;
    }
    dragging.set(true);
    offset.set(dx);
    armed.set(action==="mark" && !p.item.canMark?"skip":action);
  }
  const wide=()=>windowSize().height<500 && windowSize().width>500;
  const narrow=()=>windowSize().width<370 || fontScale()>1.15 || wide();
  return <View class="flex-1 gap-3 pb-3" style={{flexDirection:wide()?"row":"column"}}>
    <View class="flex-1 min-h-24 overflow-hidden" testID="card"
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
        <Button class="flex-1 rounded-[24px] focus-visible:border-2 focus-visible:border-primary" accessibilityLabel={`Подробнее: ${p.item.name}`} onPress={()=>{
          if (!dragging() && !exiting() && !p.busy) p.inspect();
        }}>
          <Preview item={p.item} content={p.content} loading={p.loading}/>
        </Button>
      </View>
      <If when={armed()}>
        <View class={`absolute top-4 self-center rounded-full px-5 py-3 ${armed()==="mark"?"bg-mark":"bg-card"}`}>
          <Text class="text-base font-bold text-foreground">{armed()==="mark"?"К удалению":armed()==="skip"?"Пропустить":"Оставить"}</Text>
        </View>
      </If>
    </View>
    <View class="gap-3 justify-center" style={{width:wide()?Math.min(320,windowSize().width*.48):"100%"}}>
      <Button onPress={p.inspect} disabled={p.busy} class="min-h-14 gap-1 justify-center focus-visible:bg-muted active:opacity-70" accessibilityLabel="Подробнее">
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 text-[22px] font-bold text-foreground" style={{numberOfLines:1,textOverflow:"ellipsis-middle"}}>{p.item.name}</Text>
          <Icon name="open" ink="muted-foreground"/>
        </View>
        <Note single text={`${size(p.item.size)}  ·  ${location(p.item)}`}/>
      </Button>
      <If when={!p.item.canMark || p.full}><Note text={p.full?"Выбрано 100. Проверьте список выше.":"Для этого файла корзина недоступна."}/></If>
      <View class="flex-row gap-2 items-center">
        <Action grow icon={narrow()?undefined:p.item.canMark?"mark":"back"} label={p.item.canMark?"Убрать":"Пропуск"}
          tone={p.item.canMark?"mark":"quiet"} hint={p.item.canMark?"Добавить в список к удалению":"Перейти дальше"}
          disabled={p.busy || p.full} press={()=>void commit(p.item.canMark?"mark":"skip")}/>
        <Action compact icon="undo" label="Отменить шаг" disabled={p.busy || !p.canUndo} press={p.undo}/>
        <Action grow icon={narrow()?undefined:"keep"} label="Оставить" tone="primary" disabled={p.busy} press={()=>void commit("keep")}/>
      </View>
    </View>
  </View>;
}
