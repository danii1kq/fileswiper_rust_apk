import { Button } from "nsh/base";
import { createMotion, effect, fontScale, Image, reduceMotion, signal, Text, token, View, windowSize, type GestureResponderEvent } from "nsh";
import { families, size, swipe, swipeDistance, location, type FileRow, type Verdict } from "../session";
import { Action, duration, Icon, motion, Note, pressed, pressStyle, Title } from "./controls";

function Decision(p:{verdict:Verdict}) {
  const pop=createMotion({enter:{keyframes:{scale:[.8,1.06,1],opacity:[0,1,1]},duration:170,easing:"easeOut"}});
  const keep=()=>p.verdict==="keep", skip=()=>p.verdict==="skip";
  const ink=()=>keep()?"keep-foreground":skip()?"primary":"mark-foreground";
  return <View class={`absolute top-5 self-center flex-row items-center gap-2 rounded-full px-5 py-3 ${keep()?"bg-keep":skip()?"bg-tint":"bg-mark"}`} style={{...pop.style,pointerEvents:"none"}}>
    <Icon name={keep()?"keep":skip()?"back":"mark"} ink={ink()}/>
    <Text class={`text-base font-bold text-${ink()}`}>{keep()?"Оставить":skip()?"Пропустить":"К удалению"}</Text>
  </View>;
}

function SwipeHint(p:{offset:number; distance:number; canMark:boolean}) {
  const fraction=()=>Math.min(1,Math.abs(p.offset)/p.distance);
  const keep=()=>p.offset>0;
  return <View accessibilityElementsHidden
    class={`absolute top-0 bottom-0 left-0 right-0 rounded-[26px] justify-center px-5 ${keep()?"items-start bg-keep":p.canMark?"items-end bg-mark":"items-end bg-tint"}`}
    style={{pointerEvents:"none",opacity:reduceMotion()?1:fraction()}}>
    <View class="w-16 h-16 bg-card items-center justify-center rounded-full"
      style={{transform:[{scale:reduceMotion()?1:.6+fraction()*.4},{rotate:`${reduceMotion()?0:(1-fraction())*(keep()?-25:25)}deg`}]}}>
      <Icon name={keep()?"keep":p.canMark?"mark":"back"} ink={keep()?"keep-foreground":p.canMark?"mark-foreground":"primary"}/>
    </View>
  </View>;
}

function FileArt(p:{item:FileRow}) {
  const compact=()=>windowSize().height<520;
  const hue=()=>p.item.family==="audio"?"keep":p.item.family==="video"?"mark":"tint";
  const ink=()=>p.item.family==="audio"?"keep-foreground":p.item.family==="video"?"mark-foreground":"primary";
  return <View class="justify-center items-center" style={{width:compact()?70:156,height:compact()?68:156}}>
    <If when={!compact()}>
      <View class="absolute w-32 h-32 rounded-full bg-card" style={{opacity:.45}}/>
      <View class="absolute bg-primary rounded-[23px]" style={{width:88,height:106,transform:[{translateX:-16},{rotate:"-17deg"}]}}/>
      <View class="absolute w-3 h-3 rounded-full bg-primary top-4 right-3"/>
      <View class="absolute w-2 h-2 rounded-full bg-primary bottom-5 left-2"/>
    </If>
    <View class="items-center justify-center bg-card rounded-[23px]"
      style={{width:compact()?64:94,height:compact()?68:110,transform:[{rotate:compact()?"0deg":"9deg"}]}}>
      <View class={`items-center justify-center rounded-[16px] ${compact()?"w-12 h-12":"w-[72px] h-[72px]"} bg-${hue()}`}>
        <Icon large={!compact()} name={p.item.family} ink={ink()}/>
      </View>
      <If when={!compact()}><View class="w-10 h-1.5 mt-2 rounded-full bg-muted"/></If>
    </View>
  </View>;
}

function Preview(p: {item:FileRow; content:string; loading:boolean}) {
  const extension=()=>p.item.name.includes(".") ? p.item.name.split(".").pop()!.slice(0,9).toUpperCase() : families[p.item.family];
  return <View class="flex-1 min-h-24 rounded-[24px] bg-stage overflow-hidden justify-center items-center">
    <If when={p.content.startsWith("data:image/")} else={
      <If when={p.content} else={
        <View class="w-full flex-1 items-center justify-center gap-2 p-3"
          style={{backgroundImage:`linear-gradient(155deg, ${token("stage")}, ${token("background")}, ${token("stage")})`}}>
          <FileArt item={p.item}/>
          <Title text={extension()}/>
          <Note single text={p.loading?"Загружаем…":families[p.item.family]}/>
        </View>
      }>
        <View class="w-full flex-1 p-5 bg-card">
          <Text class="text-base text-foreground" style={{numberOfLines:10}}>{p.content}</Text>
        </View>
      </If>
    }>
      <Image src={p.content} class="w-full flex-1" style={{objectFit:"contain"}}
        fadeDuration={duration(motion.fade)}/>
    </If>
  </View>;
}

export function Deck(p: {
  item:FileRow; content:string; loading:boolean; busy:boolean; canUndo:boolean; full:boolean; cursor:number; more:boolean;
  inspect:()=>void; folder:()=>void; decide:(v:Verdict)=>Promise<boolean>; undo:()=>void;
}) {
  const offset = signal(0), dragging = signal(false), armed = signal<Verdict|null>(null);
  const exiting = signal(false);
  const instant = signal(false);
  const arrival=createMotion({enter:{keyframes:{translateY:[20,0],opacity:[.4,1],scale:[.96,1]},duration:260,easing:"easeOut"}});
  let cursor=p.cursor;
  const directions=new Map<number,number>();
  effect(()=>{
    if (cursor===p.cursor) return;
    const undo=p.cursor<cursor;
    cursor=p.cursor;
    const side=undo ? directions.get(cursor) ?? 0 : 0;
    void arrival.play({
      keyframes:{translateY:[side?0:14,0],translateX:[64*side,0],rotate:[4*side,0],
        scale:[undo ? .99 : .95,1],opacity:[.55,1]},
      duration:undo?285:215,easing:[.16,.82,.27,1],
    });
  });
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
    armed.set(v);
    start = undefined;
    const direction=v==="keep"?1:-1;
    directions.set(cursor,direction);
    if (directions.size>100) directions.delete(directions.keys().next().value!);
    offset.set(direction * (width+56));
    const saved = await p.decide(v);
    instant.set(saved);
    exiting.set(false);
    cancel();
    if (saved) requestAnimationFrame(()=>instant.set(false));
  }
  function move(e: GestureResponderEvent, release: boolean) {
    if (exiting()) return;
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
    <View class="flex-1 min-h-24 overflow-hidden rounded-[27px]" testID="card"
      onLayout={e=>{ if (start) cancel(); width=e.bounds.size.width; }}
      onTouchStart={e=>{
        if (exiting() || p.busy) return;
        if (e.touches.length>1 || start || e.pageX<20 || e.pageX>windowSize().width-20) return cancel();
        start={x:e.pageX,y:e.pageY,id:e.identifier,index:p.item.index};
      }}
      onTouchMove={e=>move(e,false)} onTouchEnd={e=>move(e,true)} onTouchCancel={()=>{if (!exiting()) cancel();}}>
      <If when={p.more}>
        <View class="absolute left-7 right-7 top-0 bottom-6 bg-border rounded-[26px]"/>
        <View class="absolute left-3 right-3 top-2 bottom-4 bg-tint rounded-[26px]"/>
      </If>
      <If when={offset()!==0}>
        <SwipeHint offset={offset()} distance={swipeDistance(width)} canMark={p.item.canMark}/>
      </If>
      <View class="flex-1" style={{...arrival.style,marginTop:p.more?16:0}}>
        <View class="flex-1" style={{
          transform:[{translateX:offset()},{rotate:`${reduceMotion()?0:Math.min(4,Math.max(-4,offset()/36))}deg`}],
          transitionProperty:"transform",transitionTimingFunction:exiting()?"ease-in":"cubic-bezier(.2,.86,.25,1)",transitionDuration:dragging() || instant()?0:duration(motion.exit),
        }}>
          <Button class="flex-1 rounded-[27px] bg-card p-1 focus-visible:border-2 focus-visible:border-primary" accessibilityLabel={`Просмотреть: ${p.item.name}`} onPress={()=>{
            if (!dragging() && !exiting() && !p.busy) p.inspect();
          }}>
            <Preview item={p.item} content={p.content} loading={p.loading}/>
            <View class="absolute right-4 top-4 w-10 h-10 bg-card rounded-full justify-center items-center">
              <Icon small name="expand" ink="primary"/>
            </View>
          </Button>
        </View>
      </View>
      <If when={armed()}>{value=><Decision verdict={value()}/>}</If>
    </View>
    <View class="gap-3 justify-center" style={{width:wide()?Math.min(320,windowSize().width*.48):"100%"}}>
      <View class="flex-row items-center gap-1 bg-card rounded-[22px] p-3">
        <Button onPress={p.inspect} disabled={p.busy} class="flex-1 min-h-14 gap-1 justify-center focus-visible:bg-muted"
          style={pressStyle()} activeStyle={pressed()} accessibilityLabel="Просмотреть файл">
          <Text class="text-[19px] font-bold text-foreground" style={{numberOfLines:1,textOverflow:"ellipsis-middle"}}>{p.item.name}</Text>
          <Note single text={`${size(p.item.size)}  ·  ${location(p.item)}`}/>
        </Button>
        <Action compact tone="tint" icon="locate" label="Показать в папке" disabled={p.busy} press={p.folder}/>
      </View>
      <If when={!p.item.canMark || p.full}><Note text={p.full?"Выбрано 100. Проверьте список выше.":"Для этого файла корзина недоступна."}/></If>
      <View class="flex-row gap-2 items-center">
        <Action grow icon={narrow()?undefined:p.item.canMark?"mark":"back"} label={p.item.canMark?"Убрать":"Пропуск"}
          tone={p.item.canMark?"mark":"quiet"} hint={p.item.canMark?"Добавить в список к удалению":"Перейти дальше"}
          disabled={p.busy || p.full} press={()=>void commit(p.item.canMark?"mark":"skip")}/>
        <Action compact tone="surface" icon="undo" label="Отменить шаг" disabled={p.busy || !p.canUndo} press={p.undo}/>
        <Action grow icon={narrow()?undefined:"keep"} label="Оставить" tone="keep" disabled={p.busy} press={()=>void commit("keep")}/>
      </View>
    </View>
  </View>;
}
