import { announce, batch, effect, Image, lifecycle, List, resource, Scroll, signal, Text, View, windowSize } from "nsh";
import { BackHandler } from "nsh/mobile";
import { empty, families, location, orders, size, totalSize, type Family, type Snapshot, type Sort, type Source, type Verdict } from "./session";
import { Action, duration, Heading, motion, Note, Row, Title } from "./ui/controls";
import { Deck, Preview } from "./ui/deck";
import folder from "./ui/folder.svg";

type Page="deck"|"options"|"inspect"|"review"|"confirm"|"result";

function Access(p:{request:()=>void; pick:()=>void; message:string}) {
  const short=()=>windowSize().height<660;
  return <Scroll class="flex-1" contentStyle={{flexGrow:1}}>
    <View class="flex-1 px-2 pt-4 pb-3">
      <Title text="FileSwiper"/>
      <View class="flex-1 justify-center items-center py-3">
        <Image src={folder} accessibilityElementsHidden fadeDuration={0}
          style={{width:"100%",maxWidth:340,height:short()?142:Math.min(285,windowSize().height*.32),objectFit:"contain"}}/>
      </View>
      <View class="gap-3 pb-6">
        <Title large text="Разберите файлы свайпами"/>
        <Text class="text-base leading-6 text-muted-foreground">Влево, чтобы убрать. Вправо, чтобы оставить. В корзину файлы попадут только после подтверждения.</Text>
        <Note text={p.message || "Разрешите доступ ко всем файлам в настройках Android. Начнём с самых крупных."}/>
      </View>
      <Action label="Дать доступ ко всем файлам" tone="primary" press={p.request}/>
      <Action label="Выбрать вручную" tone="plain" press={p.pick} hint="Просмотр без удаления"/>
    </View>
  </Scroll>;
}

export function FileSwiper(p:{library:Source}) {
  const state=signal<Snapshot>(empty), page=signal<Page>("deck");
  const busy=signal(false), loading=signal(true), zoom=signal(false);
  const error=signal(""), notice=signal("");
  const current=()=>state().current, marks=()=>state().marks;
  const access=()=>!state().device && !state().count;
  const tray=()=>`К удалению: ${marks().length}`;
  const source=p.library;
  let reload=false;

  function go(to:Page) {
    if (busy()) return;
    batch(()=>{page.set(to); zoom.set(false); notice.set("");});
  }
  function back() {
    if (busy()) return true;
    if (error()) { void run("load"); return true; }
    if (page()==="deck") return false;
    go(page()==="confirm"?"review":"deck");
    return true;
  }
  BackHandler.on("press",back);

  async function run(command:string|object, to:Page="deck", delay=0) {
    if (busy()) return false;
    const external=typeof command==="string";
    busy.set(true);
    error.set("");
    notice.set("");
    if (external) loading.set(true);
    try {
      const [reply]=await Promise.all([
        source.run(state().rev, external ? command : JSON.stringify(command)),
        delay ? new Promise<void>(done=>setTimeout(done,delay)) : undefined,
      ]);
      const next:Snapshot=JSON.parse(reply);
      batch(()=>{
        state.set(next);
        page.set((to==="inspect" && !next.current) || (to==="review" && !next.marks.length)?"deck":to);
        if (command==="request" && !next.device) notice.set("Доступ не выдан. Включите разрешение в Android или выберите файлы вручную.");
        if (next.interrupted) notice.set("Проверьте список. Прерванная операция не повторялась.");
        if (next.marks.length===100 && to==="deck") page.set("review");
        zoom.set(false);
      });
      if (next.confirmed!==undefined) announce(`В корзине: ${next.confirmed}. Без подтверждения: ${next.failed}.`);
      return true;
    } catch {
      if ((command==="request" || command==="pick") && !error()) {
        notice.set(command==="request"?"Не удалось открыть разрешения. Проверьте настройки Android.":"Не удалось прочитать файлы. Выберите до 200 файлов за раз.");
      } else if (external && command.startsWith("viewer:")) {
        notice.set("Нет доступа к файлу или подходящего приложения.");
      } else {
        error.set("Не удалось обновить список. Проверьте доступ и свободное место.");
      }
      return false;
    } finally {
      batch(()=>{busy.set(false); loading.set(false);});
      if (reload && lifecycle()==="active") {
        reload=false;
        void run("load");
      }
    }
  }

  effect(()=>{
    if (lifecycle()!=="active") return;
    queueMicrotask(()=>{
      if (lifecycle()!=="active") return;
      if (!busy()) void run("load",page()==="confirm"?"review":page()==="result"?"deck":page());
      else if (!loading()) reload=true;
    });
  });
  const image=resource(()=>{
    const item=current();
    if (!item || loading() || lifecycle()!=="active" || (page()!=="deck" && page()!=="inspect")) return null;
    return {revision:state().rev,index:item.index};
  },async key=>({...key,data:await source.preview(key.revision,key.index)}));
  function content() {
    const result=image();
    return result && !image.loading() && result.revision===state().rev && result.index===current()?.index ? result.data ?? "" : "";
  }
  async function decide(verdict:Verdict) {
    const item=current();
    if (!item) return false;
    const saved=await run({action:"decide",index:item.index,verdict},"deck",duration(motion.exit));
    if (saved) announce(verdict==="mark"?tray():verdict==="keep"?"Оставлено":"Пропущено");
    return saved;
  }
  const undo=()=>void run({action:"undo"});
  const request=()=>void run("request"), pick=()=>void run("pick");
  const change=(family:Family,sort:Sort)=>void run({action:"order",family,sort});

  return <View class="flex-1 bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]">
    <If when={lifecycle()==="active"}>
      <View class="flex-1 px-4">
        <If when={loading()}>
          <View class="flex-1 justify-center items-center gap-3"><Title text="FileSwiper"/><Note text="Проверяем файлы…"/></View>
        </If>
        <If when={error()}>
          <View class="flex-1 justify-center gap-4">
            <Title text="Список недоступен"/><Note text={error()}/>
            <Action label="Обновить" tone="primary" press={()=>void run("load")}/>
            <Action label="Выбрать вручную" press={pick}/>
          </View>
        </If>
        <If when={!loading() && !error()}>
          <If when={access()} else={
            <View class="flex-1">
              <If when={notice()}><Note text={notice()}/></If>
              <If when={page()==="deck"}>
                <View class="flex-row items-center justify-between py-2 gap-2">
                  <Action compact icon="tune" label="Порядок и доступ" disabled={busy()} press={()=>go("options")}/>
                  <View class="flex-1 items-center">
                    <Text class="text-base font-bold text-foreground" style={{numberOfLines:1}}>{families[state().family]}</Text>
                    <Note single text={`${Math.min(state().total,state().cursor+1)} из ${state().total}`}/>
                  </View>
                  <Action icon="mark" tone={marks().length?"mark":"quiet"} label={String(marks().length)}
                    accessibleName={tray()} disabled={busy() || !marks().length} press={()=>go("review")} id="tray"/>
                </View>
                <View class="h-1 bg-muted rounded-full overflow-hidden mb-3">
                  <View class="h-1 bg-primary rounded-full" style={{width:`${100*state().cursor/Math.max(1,state().total)}%`}}/>
                </View>
                <If when={current()} else={
                  <Scroll class="flex-1" contentStyle={{flexGrow:1}}>
                    <View class="flex-1 justify-center gap-3 py-4">
                      <Title large text={state().count?"Всё просмотрено":"Файлы не найдены"}/>
                      <If when={marks().length>0}>
                        <Note text={`${tray()}  ·  ${totalSize(marks())}`}/>
                        <Action tone="primary" label="Проверить список" press={()=>go("review")}/>
                      </If>
                      <If when={state().canUndo}><Action label="Отменить шаг" icon="undo" press={undo}/></If>
                      <If when={state().family!=="all"}><Action label="Все файлы" press={()=>change("all",state().sort)}/></If>
                      <If when={state().count>0}><Action label="Посмотреть заново" press={()=>void run({action:"restart"})}/></If>
                      <Action label="Обновить" press={()=>void run("load")}/>
                      <If when={!state().count}><Action label="Выбрать вручную" press={pick}/></If>
                    </View>
                  </Scroll>
                }>{item=><Deck item={item()} content={content()} loading={image.loading()} busy={busy()}
                  canUndo={state().canUndo} full={marks().length>=100} inspect={()=>go("inspect")} decide={decide} undo={undo}/>}
                </If>
              </If>
              <If when={page()==="options"}>
                <Heading text="Порядок и доступ" back={back} busy={busy()}/>
                <Scroll class="flex-1">
                  <View class="py-3"><Note text={state().device?"Память устройства":"Выбранные вручную · только чтение"}/></View>
                  <If when={!state().device}><Row label="Дать доступ ко всем файлам" press={request}/></If>
                  <Row label="Обновить список" press={()=>void run("load")}/>
                  <Row label="Выбрать вручную" detail="Только просмотр" press={pick}/>
                  <If when={!state().device}><Row label="Отключить выбранные файлы" press={()=>void run("disconnect")}/></If>
                  <View class="pt-6"><Note text="Показывать"/></View>
                  <Each of={Object.keys(families) as Family[]}>{key=>
                    <Row label={families[key()]} selected={key()===state().family} disabled={busy()} press={()=>change(key(),state().sort)}/>
                  }</Each>
                  <View class="pt-6"><Note text="Порядок"/></View>
                  <Each of={Object.keys(orders) as Sort[]}>{key=>
                    <Row label={orders[key()]} selected={key()===state().sort} disabled={busy()} press={()=>change(state().family,key())}/>
                  }</Each>
                </Scroll>
              </If>
              <If when={page()==="inspect" ? current() : null}>{item=>
                <View class="flex-1 gap-3 pb-3">
                  <Heading text="Сведения" back={back} busy={busy()}/>
                  <Preview inspect item={item()} loading={image.loading()} content={content()} zoom={zoom()}/>
                  <Scroll style={{maxHeight:windowSize().height*.42}}>
                    <View class="gap-2">
                      <Title text={item().name}/>
                      <Note text={`${families[item().family]}  ·  ${size(item().size)}  ·  ${location(item())}`}/>
                      <If when={content().startsWith("data:image/")}><Action label={zoom()?"Вписать":"Увеличить"} press={()=>zoom.set(!zoom())}/></If>
                      <Action label="Открыть в приложении" icon="open" press={()=>void run(`viewer:${item().index}`)}/>
                      <Note text="Приложение получит доступ на чтение этого файла."/>
                    </View>
                  </Scroll>
                </View>
              }</If>
              <If when={page()==="review" || page()==="confirm"}>
                <Heading text={page()==="review"?"К удалению":"В корзину?"} back={back} busy={busy()}/>
                <View class="gap-2 py-3">
                  <Title large text={totalSize(marks())}/>
                  <Note text={page()==="review"?`Выбрано: ${marks().length}. Пока всё на месте.`:
                    `Файлов: ${marks().length}. Android может автоматически очистить корзину. Место освободится после её очистки.`}/>
                </View>
                <List class="flex-1" each={marks()} keyExtractor={r=>String(r.index)}>
                  {row=><View class="flex-row gap-2 py-3 items-center border-b border-border">
                    <View class="flex-1 gap-1">
                      <Text class="text-base font-semibold text-foreground">{row().name}</Text>
                      <Note text={`${size(row().size)}  ·  ${location(row())}`}/>
                    </View>
                    <If when={page()==="review"}>
                      <Action compact icon="undo" label={`Оставить ${row().name}`} disabled={busy()}
                        press={()=>void run({action:"keep",index:row().index},marks().length>1?"review":"deck")}/>
                    </If>
                  </View>}
                </List>
                <View class="py-3 gap-2">
                  <If when={page()==="review"} else={
                    <View>
                      <Action label={busy()?"Перемещаем…":"Переместить в корзину"} tone="danger" disabled={busy() || !marks().length}
                        press={()=>void run({action:"confirm",indices:marks().map(r=>r.index)},"result")}/>
                      <Action label="Отмена" tone="plain" disabled={busy()} press={back}/>
                    </View>
                  }>
                    <Action label="Продолжить" tone="primary" disabled={busy() || !marks().length} press={()=>go("confirm")}/>
                  </If>
                </View>
              </If>
              <If when={page()==="result"}>
                <View class="flex-1 justify-center gap-4">
                  <Title large text={`В корзине: ${state().confirmed ?? 0}`}/>
                  <If when={state().failed}><Note text={`Без подтверждения: ${state().failed}. Проверьте доступ и обновите список.`}/></If>
                  <Note text="Восстановление и очистка доступны в системной корзине."/>
                  <Action label="Готово" tone="primary" press={()=>void run("load")}/>
                </View>
              </If>
            </View>
          }>
            <Access request={request} pick={pick} message={notice()}/>
          </If>
        </If>
      </View>
    </If>
  </View>;
}
