import { fontScale, List, resource, Scroll, signal, Text, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { families, fileCount, orders, periodName, size, type Family, type Period, type Snapshot, type Sort, type Source } from "../session";
import { Action, duration, Heading, Icon, motion, Note, Row, Title } from "./controls";

function PeriodRow(p:{group:Period; open:(key:string)=>void; busy:boolean}) {
  const all=()=>!p.group.period;
  const complete=()=>p.group.done===p.group.count;
  const volume=()=>p.group.unknown===p.group.count ? "" : `  ·  ${p.group.unknown?"от ":""}${size(p.group.size)}`;
  const progress=()=>complete()?"Просмотрено":p.group.done ? `Осталось: ${p.group.count-p.group.done}` : "";
  const detail=()=>fileCount(p.group.count)+volume();
  return <Button testID={`period-${p.group.period || "all"}`} disabled={p.busy}
    accessibilityLabel={[periodName(p.group.period),detail(),progress()].filter(Boolean).join(", ")}
    onPress={()=>p.open(p.group.period)}
    class={`flex-row items-center gap-3 py-4 active:opacity-70 focus-visible:border-2 focus-visible:border-primary ${all()?"bg-muted px-4 rounded-[20px]":"border-b border-border"}`}
    style={{transitionProperty:"opacity",transitionDuration:duration(motion.press)}}>
    <View class="flex-1 gap-1">
      <Text class={`text-[19px] font-semibold ${all()?"text-primary":"text-foreground"}`}>{periodName(p.group.period)}</Text>
      <Note text={detail()}/>
      <If when={progress()}><Text class="text-sm text-primary">{progress()}</Text></If>
    </View>
    <Icon name={complete()?"keep":"arrow"} ink={complete() || all()?"primary":"muted-foreground"}/>
  </Button>;
}

export function Months(p:{
  source:Source; state:Snapshot; busy:boolean; open:(key:string)=>void;
  filter:()=>void; refresh:()=>void; reset:()=>void; tray:()=>void;
}) {
  const groups=resource(()=>p.state.rev, async rev=>JSON.parse(await p.source.periods(rev)) as Period[]);
  const compact=()=>windowSize().height<550;
  const marks=()=>p.state.marks.length;
  const summary=()=>`${families[p.state.family]}  ·  ${orders[p.state.sort].toLowerCase()}`;
  return <View class="flex-1">
    <View class="flex-row items-center gap-2 py-2">
      <View class="flex-1"><Title text={compact()?"Выберите месяц":"FileSwiper"}/></View>
      <Action icon="mark" tone={marks()?"mark":"quiet"} label={String(marks())}
        accessibleName={`К удалению: ${marks()}`} disabled={p.busy || !marks()} press={p.tray} id="tray"/>
    </View>
    <If when={!compact()}>
      <View class="pt-2 pb-3 gap-2">
        <Title large={fontScale()<=1.15 && windowSize().width>340} text="Выберите месяц"/>
        <Note text={p.state.device?"Нажмите на карточку, чтобы открыть файл. Смахните влево, чтобы отметить, вправо, чтобы оставить.":"Выбранные вручную файлы доступны только для просмотра."}/>
      </View>
    </If>
    <Button onPress={p.filter} disabled={p.busy} accessibilityLabel="Фильтры" accessibilityHint={summary()}
      class="min-h-14 py-2 mb-2 flex-row items-center gap-3 active:opacity-70 focus-visible:bg-muted">
      <View class="w-12 h-12 items-center justify-center rounded-full bg-primary"><Icon name="tune" ink="primary-foreground"/></View>
      <View class="flex-1 gap-1">
        <Text class="text-base font-semibold text-foreground">Фильтры</Text>
        <Note text={summary()}/>
      </View>
    </Button>
    <If when={groups.loading()}><Note text="Считаем файлы…"/></If>
    <If when={!groups.loading() && !groups.error() && groups()?.length}>
      <List class="flex-1" each={groups() ?? []} keyExtractor={g=>g.period || "all"}>
        {group=><PeriodRow group={group()} busy={p.busy} open={p.open}/>}
      </List>
    </If>
    <If when={!groups.loading() && (groups.error() || !groups()?.length)}>
      <Scroll class="flex-1" contentStyle={{flexGrow:1}}>
        <View class="flex-1 justify-center gap-3 py-4">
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
  return <View class="flex-1">
    <Heading text="Фильтры" back={p.back} busy={p.busy}/>
    <Scroll class="flex-1">
      <View class="pt-3"><Note text="Тип файлов"/></View>
      <Each of={Object.keys(families) as Family[]}>{key=>
        <Row label={families[key()]} selected={key()===family()} disabled={p.busy} press={()=>family.set(key())}/>
      }</Each>
      <View class="pt-6"><Note text="Порядок внутри месяца"/></View>
      <Each of={Object.keys(orders) as Sort[]}>{key=>
        <Row label={orders[key()]} selected={key()===sort()} disabled={p.busy} press={()=>sort.set(key())}/>
      }</Each>
      <View class="pt-6"><Note text={p.state.device?"Память устройства":"Выбранные вручную · только чтение"}/></View>
      <If when={!p.state.device}><Row label="Дать доступ ко всем файлам" press={p.request}/></If>
      <Row label="Обновить список" press={p.refresh}/>
      <Row label="Выбрать вручную" detail="Только просмотр" press={p.pick}/>
      <If when={!p.state.device}><Row label="Отключить выбранные файлы" press={p.disconnect}/></If>
    </Scroll>
    <View class="py-3">
      <Action tone="primary" label="Показать месяцы" disabled={p.busy} press={()=>p.apply(family(),sort())}/>
    </View>
  </View>;
}
