import { reduceMotion, resource, signal, Text, Video, View, type VideoRef } from "nsh";
import { Slider } from "nsh/base";
import { releaseSpeed, swipe, swipeDuration, type FileRow, type Source, type ViewerPage, type Verdict } from "../session";
import { Action, Icon, Note } from "./controls";

function clock(n:number) {
  const seconds=Math.max(0,Math.floor(n));
  return Math.floor(seconds/60)+":"+String(seconds%60).padStart(2,"0");
}

export function InlinePlayer(p:{
  source:Source; item:FileRow; rev:number; position:string; exit?:Verdict;
  close:()=>void; inspect:()=>void; decide:(v:Verdict)=>void;
}) {
  const paused=signal(false), ended=signal(false), failed=signal(false);
  const elapsed=signal(0), length=signal(0), seeking=signal<number|null>(null);
  const x=signal(0), dragging=signal(false);
  const cue=signal("");
  const audio=()=>p.item.family==="audio";
  let player:VideoRef|undefined;
  let start:{id:number;x:number;y:number;time:number;last:number;velocity:number}|undefined, width=360;
  const slide=()=>p.exit?(p.exit==="keep"?1:-1)*(width+96):x();
  const media=resource(()=>({rev:p.rev,index:p.item.index}),async key=>{
    const raw=await p.source.inspect(key.rev,key.index,0);
    const data:ViewerPage|null=raw ? JSON.parse(raw) : null;
    return data && data.kind===p.item.family && data.data.startsWith("content://media/") ? data.data : "";
  });
  const ready=()=>!media.loading() && !media.error() && !failed() ? media() : undefined;
  function seek(to:number) {
    const position=Math.max(0,Math.min(to,length()));
    player?.seek(position);
    elapsed.set(position);
    seeking.set(null);
    ended.set(false);
  }
  function cancel() {
    start=undefined;
    cue.set("");
    dragging.set(false);
    x.set(0);
  }
  return <View class="flex-1 px-4 gap-1">
    <View class="flex-row items-center gap-2">
      <Action compact icon="back" label="Закрыть плеер" press={p.close}/>
      <View class="flex-1"><Text class="text-base text-foreground font-semibold">{audio()?"Аудио":"Видео"} · {p.position}</Text></View>
      <Action compact icon="open" label="Открыть просмотр" press={p.inspect}/>
    </View>
    <If when={ready()} else={
      <View class="flex-1 justify-center gap-2">
        <If when={media.loading()} else={
          <View class="gap-2">
            <Note text="Не удалось воспроизвести файл."/>
            <Action label="Другие способы просмотра" press={p.inspect}/>
          </View>
        }><Note text="Загружаем…"/></If>
      </View>
    }>{uri=>
      <View class="flex-1">
        <View class="flex-1 bg-stage overflow-hidden rounded-[20px] items-center justify-center"
          onLayout={e=>{width=e.bounds.size.width;}}
          style={{transform:[{translateX:slide()},{rotate:reduceMotion()?0:Math.max(-10,Math.min(10,slide()/22))+"deg"}],
            transitionProperty:"transform",transitionDuration:dragging() || reduceMotion()?0:swipeDuration()}}
          onTouchStartCapture={e=>{
            if(e.touches.length>1) return cancel();
            start={id:e.identifier,x:e.pageX,y:e.pageY,time:e.timestamp,last:e.pageX,velocity:0};
            dragging.set(true);
          }}
          onTouchMoveCapture={e=>{
            if (!start || start.id!==e.identifier) return;
            releaseSpeed(start,e.pageX,e.timestamp);
            const dx=e.pageX-start.x;
            x.set(dx);
            const verdict=swipe(dx,e.pageY-start.y,width);
            cue.set(verdict==="keep"?"Оставить":verdict?(p.item.canMark?"Убрать":"Пропуск"):"");
          }}
          onTouchCancelCapture={cancel}
          onTouchEndCapture={e=>{
            if (!start || start.id!==e.identifier) return;
            const dx=e.pageX-start.x;
            const verdict=swipe(dx,e.pageY-start.y,width,releaseSpeed(start,e.pageX,e.timestamp));
            cancel();
            if(verdict) p.decide(verdict==="mark" && !p.item.canMark?"skip":verdict);
          }}>
          <Video ref={ref=>{player=ref;}} src={uri()} controls={false} paused={paused() || !!p.exit}
            class={audio()?"w-1 h-1":"w-full h-full"} style={{objectFit:"contain"}}
            onLoad={e=>length.set(Math.max(0,e.duration))}
            onProgress={e=>{
              if (e.duration>0) length.set(e.duration);
              if (seeking()===null && !ended()) elapsed.set(e.currentTime);
            }}
            onEnd={()=>{paused.set(true);ended.set(true);elapsed.set(length());}}
            onError={()=>failed.set(true)}/>
          <If when={audio()}>
            <View class="gap-3 items-center px-4">
              <Icon name="audio" large ink="primary"/>
              <Text class="font-bold text-lg text-center text-foreground" style={{numberOfLines:2}}>{p.item.name}</Text>
            </View>
          </If>
        </View>
        <If when={!!cue()}><Text class="text-center text-foreground font-bold">{cue()}</Text></If>
        <View class="flex-row items-center gap-3">
          <Note text={clock(seeking()??elapsed())}/>
          <Slider class="flex-1" trackClass="h-12 justify-center" indicatorClass="h-1.5 bg-muted rounded-full"
            rangeClass="bg-primary rounded-full" thumbClass="w-4 h-4 bg-primary rounded-full"
            accessibilityLabel="Перемотка" disabled={!length()} max={length()||1} step={0}
            value={seeking()??elapsed()} onChange={e=>seeking.set(Number(e.value))} onChangeEnd={e=>seek(Number(e.value))}/>
          <Note text={clock(length())}/>
        </View>
        <View class="flex-row gap-2">
          <Action label="-10 с" accessibleName="Назад на 10 секунд" disabled={!length()} press={()=>seek(elapsed()-10)}/>
          <Action grow tone="primary" label={ended()?"Заново":paused()?"Продолжить":"Пауза"}
            press={()=>{if(ended()) seek(0);paused.set(!paused());}}/>
          <Action label="+10 с" accessibleName="Вперёд на 10 секунд" disabled={!length()} press={()=>seek(elapsed()+10)}/>
        </View>
      </View>
    }</If>
  </View>;
}
