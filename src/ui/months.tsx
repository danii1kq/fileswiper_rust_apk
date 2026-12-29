import { createMotion, fontScale, Image, List, resource, Scroll, signal, Text, token, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { families, fileCount, orders, periodName, size, type Family, type Period, type Snapshot, type Sort, type Source } from "../session";
import { Action, Brand, enterPage, Heading, Icon, Note, pressed, pressStyle, Prints, Row, Title, Tray } from "./controls";
import snow from "./seasons/snow.svg";
import night from "./seasons/night.svg";
import bloom from "./seasons/bloom.svg";
import sea from "./seasons/sea.svg";
import sunset from "./seasons/sunset.svg";
import unknown from "./seasons/unknown.svg";

const scenes=[unknown,snow,night,bloom,bloom,bloom,sea,sea,sea,sunset,sunset,sunset,night];
const detail=(g:Period)=>fileCount(g.count)+(g.unknown===g.count?"":`  ·  ${g.unknown?"от ":""}${size(g.size)}`);
const progress=(g:Period)=>g.done===g.count?"Просмотрено":g.done ? `Осталось: ${g.count-g.done}` : "";

type PeriodProps={group:Period; open:(key:string)=>void; busy:boolean};
function Cover(p:PeriodProps) {
  const small=()=>windowSize().width<350 || fontScale()>1.15;
  const short=()=>windowSize().height<500;
  const fill=createMotion({enter:{keyframes:{scaleX:[0,1]},duration:480,easing:"easeOut"}});
  return <Button testID="period-all" disabled={p.busy} onPress={()=>p.open("")}
    accessibilityLabel={`За всё время, ${detail(p.group)}, просмотрено ${p.group.done} из ${p.group.count}`}
    class="rounded-[26px] bg-cover px-5 overflow-hidden focus-visible:border-2 focus-visible:border-primary"
    activeStyle={pressed()} style={{...pressStyle(),backgroundImage:`linear-gradient(115deg, ${token("cover")}, ${token("cover-end")})`}}>
    <View class="flex-row items-center py-3">
      <View class="flex-1 gap-1">
        <Text class="text-on-cover font-bold text-[24px] leading-[30px]" style={{letterSpacing:-.55}}>За всё время</Text>
        <Text class="text-on-cover text-sm">{detail(p.group)}</Text>
        <If when={!short()}>
          <View class="flex-row items-center self-start rounded-full bg-on-cover gap-1 px-3 py-2 mt-3">
            <Text class="text-sm font-bold text-cover">{p.group.done && p.group.done<p.group.count?"Продолжить":"Открыть"}</Text>
            <Icon name="arrow" small ink="cover"/>
          </View>
        </If>
      </View>
      <If when={!small() || !short()}>
        <Prints width={small()?88:Math.min(175,windowSize().width*.37)} height={short()?72:128}/>
      </If>
    </View>
    <If when={!short()}>
      <View class="pb-4 gap-2">
        <View class="flex-row justify-between items-center">
          <Text class="text-on-cover text-sm">Просмотрено</Text>
          <Text class="text-on-cover text-sm font-semibold">{p.group.done} из {p.group.count}</Text>
        </View>
        <View class="h-1.5 rounded-full bg-track overflow-hidden">
          <View class="h-1.5 rounded-full bg-accent" style={{width:`${100*p.group.done/p.group.count}%`,transformOrigin:"left center",...fill.style}}/>
        </View>
      </View>
    </If>
  </Button>;
}

function PeriodRow(p:PeriodProps) {
  const complete=()=>p.group.done===p.group.count;
  const scene=()=>scenes[Number(p.group.period.slice(5))] ?? unknown;
  return <View class="pb-2">
    <Button testID={`period-${p.group.period}`} disabled={p.busy}
      accessibilityLabel={[periodName(p.group.period),detail(p.group),progress(p.group)].filter(Boolean).join(", ")}
      onPress={()=>p.open(p.group.period)} class="flex-row items-center gap-3 p-3 rounded-[21px] bg-card focus-visible:border-2 focus-visible:border-primary"
      style={pressStyle()} activeStyle={pressed()}>
      <Image src={scene()} accessibilityElementsHidden fadeDuration={0} class="w-14 h-14 rounded-[15px]"/>
      <View class="flex-1 gap-1">
        <Text class="text-[18px] font-bold text-foreground">{periodName(p.group.period)}</Text>
        <Note text={detail(p.group)}/>
        <If when={progress(p.group)}><Text class="text-sm text-primary">{progress(p.group)}</Text></If>
      </View>
      <View class={`w-9 h-9 rounded-full justify-center items-center ${complete()?"bg-keep":"bg-background"}`}>
        <Icon small name={complete()?"keep":"arrow"} ink={complete()?"keep-foreground":"primary"}/>
      </View>
    </Button>
  </View>;
}

function FilterBar(p:{filter:()=>void; busy:boolean; summary:string}) {
  return <View class="pt-3 pb-4">
    <View class="flex-row items-center gap-1">
      <View class="flex-1"><Title text="Выберите месяц"/></View>
      <Button onPress={p.filter} disabled={p.busy} accessibilityLabel="Фильтры" accessibilityHint={p.summary}
        class="min-h-12 px-3 flex-row items-center gap-1 rounded-[18px] bg-tint focus-visible:border-2 focus-visible:border-primary"
        style={pressStyle()} activeStyle={pressed()}>
        <Icon name="tune" small ink="primary"/>
        <Text class="text-sm font-bold text-primary">Фильтры</Text>
      </Button>
    </View>
    <Note text={p.summary}/>
  </View>;
}

export function Months(p:{
  source:Source; state:Snapshot; busy:boolean; open:(key:string)=>void;
  filter:()=>void; refresh:()=>void; reset:()=>void; tray:()=>void;
}) {
  const groups=resource(()=>p.state.rev, async rev=>JSON.parse(await p.source.periods(rev)) as Period[]);
  const summary=()=>`${families[p.state.family]}  ·  ${orders[p.state.sort].toLowerCase()}`;
  const reveal=enterPage();
  return <View class="flex-1" style={reveal.style}>
    <View class="flex-row items-center justify-between py-2">
      <Brand/>
      <Tray count={p.state.marks.length} busy={p.busy} press={p.tray}/>
    </View>
    <If when={!p.state.device}><Note text="Выбранные вручную файлы доступны только для просмотра."/></If>
    <If when={groups.loading()}><Note text="Считаем файлы…"/></If>
    <If when={!groups.loading() && !groups.error() && groups()?.length}>
      <List class="flex-1" each={groups() ?? []} keyExtractor={g=>g.period || "all"}>
        {group=><If when={group().period} else={
          <View>
            <Cover group={group()} busy={p.busy} open={p.open}/>
            <FilterBar filter={p.filter} busy={p.busy} summary={summary()}/>
          </View>
        }>
          <PeriodRow group={group()} busy={p.busy} open={p.open}/>
        </If>}
      </List>
    </If>
    <If when={!groups.loading() && (groups.error() || !groups()?.length)}>
      <FilterBar filter={p.filter} busy={p.busy} summary={summary()}/>
      <Scroll class="flex-1" contentStyle={{flexGrow:1}}>
        <View class="flex-1 justify-center gap-3 py-4">
          <Icon large name="locate" ink="primary"/>
          <Title text={groups.error()?"Не удалось загрузить месяцы":p.state.count?"По этому фильтру файлов нет":"Файлы не найдены"}/>
          <If when={p.state.family!=="all"}><Action label="Сбросить фильтры" press={p.reset}/></If>
          <Action label="Обновить" tone="primary" press={p.refresh}/>
        </View>
      </Scroll>
    </If>
  </View>;
}

export function Filters(p:{
  state:Snapshot; busy:boolean; back:()=>void; apply:(family:Family,sort:Sort)=>void;
  pick:()=>void; request:()=>void; refresh:()=>void; disconnect:()=>void;
}) {
  const family=signal(p.state.family), sort=signal(p.state.sort);
  const reveal=enterPage();
  return <View class="flex-1" style={reveal.style}>
    <Heading text="Фильтры" back={p.back} busy={p.busy}/>
    <Scroll class="flex-1">
      <View class="gap-1.5 pb-3">
        <Text class="text-base font-bold text-foreground pt-3 pb-1">Тип файлов</Text>
        <Each of={Object.keys(families) as Family[]}>{key=>
          <Row icon={key()} label={families[key()]} selected={key()===family()} disabled={p.busy} press={()=>family.set(key())}/>
        }</Each>
        <Text class="text-base font-bold text-foreground pt-4 pb-1">Порядок внутри месяца</Text>
        <Each of={Object.keys(orders) as Sort[]}>{key=>
          <Row label={orders[key()]} selected={key()===sort()} disabled={p.busy} press={()=>sort.set(key())}/>
        }</Each>
        <Text class="text-base font-bold text-foreground pt-4 pb-1">{p.state.device?"Память устройства":"Выбранные вручную · только чтение"}</Text>
        <If when={!p.state.device}><Row label="Дать доступ ко всем файлам" press={p.request}/></If>
        <Row label="Обновить список" press={p.refresh}/>
        <Row label="Выбрать вручную" detail="Только просмотр" press={p.pick}/>
        <If when={!p.state.device}><Row label="Отключить выбранные файлы" press={p.disconnect}/></If>
      </View>
    </Scroll>
    <View class="py-3">
      <Action tone="primary" label="Показать месяцы" disabled={p.busy} press={()=>p.apply(family(),sort())}/>
    </View>
  </View>;
}
