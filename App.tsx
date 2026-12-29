import { announce, batch, effect, lifecycle, List, mount, resource, Scroll, signal, Text, View } from "nsh";
import { BackHandler } from "nsh/mobile";
import { Library } from "fileswiper-native";
import { defaults, empty, eligible, families, kinds, size, title, type Mode, type Scope, type Snapshot, type Verdict } from "./src/session";
import { Action, duration, motion, Note, Progress, Row, Title } from "./src/ui/controls";
import { Deck, Preview } from "./src/ui/deck";
import { Sample } from "./src/ui/samples";
import { Filters, Groups, type GroupBy } from "./src/ui/groups";

type Page = "home" | "deck" | "inspect" | "review" | "receipt" | "settings" | "sources" | "groups" | "filters" | "protect" | "switch" | "confirm";

function App() {
  const libraries = {selected:new Library("selected"), demo:new Library("demo"), practice:new Library("practice")};
  const mode = signal<Mode>("selected"), page = signal<Page>("home");
  const state = signal<Snapshot>(empty), busy = signal(false), error = signal("");
  const all = signal(false), zoom = signal(false);
  const filter = signal<Scope>(defaults);
  const by = signal<GroupBy>("month"), query = signal("");
  const draft = signal<Scope>(defaults);
  let returnTo:Page = "home";
  function groups(key:GroupBy) {
    by.set(key);
    query.set("");
    page.set("groups");
  }
  function filters(group:string) {
    returnTo = page();
    draft.set({...filter(),group,sort:group==="all"?filter().sort:"newest"});
    page.set("filters");
  }
  const current = () => state().current === null ? null : state().rows[state().current!];
  const marks = () => state().rows.filter(r=>r.verdict==="mark" && (all() || r.session===state().session));
  const candidates = () => marks().filter(r=>r.canMark && r.family!=="document");
  const simulated = signal(false);
  function simulate(outcome:"approve"|"cancel"|"interrupted") {
    void run({action:"simulate",operation:state().operation,outcome},()=>{
      simulated.set(true);
      page.set("receipt");
    });
  }
  const count = (v:Verdict, session=false) => state().rows.filter(r=>r.verdict===v && (!session || r.session===state().session)).length;
  const remaining = () => state().rows.filter(r=>eligible(r,filter())).length;
  let beforeReview: Page = "home";
  let retry: (()=>void) | undefined;
  const hidden = signal(true);

  async function run(request:object|string, then?:()=>void, target=mode(), transition=0) {
    if (busy()) return false;
    busy.set(true);
    error.set("");
    try {
      const result = libraries[target].run(state().rev, typeof request==="string"?request:JSON.stringify(request));
      const [response] = await Promise.all([result, transition ? new Promise<void>(done=>setTimeout(done,transition)) : undefined]);
      const next:Snapshot = JSON.parse(response);
      batch(()=>{
        mode.set(target);
        state.set(next);
        hidden.set(false);
        busy.set(false);
        then?.();
      });
      return true;
    } catch {
      busy.set(false);
      if (typeof request==="string" && request.startsWith("pick:")) hidden.set(false);
      if (typeof request==="string" && request.startsWith("viewer:")) {
        error.set("Не удалось открыть файл. Проверьте доступ и наличие подходящего приложения.");
        retry = ()=>void run("load",()=>page.set("home"));
        return false;
      }
      error.set(typeof request==="string" && request.startsWith("pick:")?"Выбор недоступен или отменён. Выберите файл на Android.":"Не удалось обновить данные. Проверьте доступ и свободное место.");
      retry = ()=>void run(request,then,target);
      return false;
    }
  }
  function load(target:Mode) {
    if (busy()) return;
    if (target==="practice") {
      libraries.practice.dispose();
      libraries.practice = new Library("practice");
    }
    void run("load",()=>{
      filter.set(state().scope.limit?{...state().scope,group:"all"}:defaults);
      page.set("home");
      if (target==="practice") start({...defaults,sort:"newest",limit:3});
    },target);
  }
  function start(scope:Scope) {
    if (current() && page()!=="switch") {
      draft.set(scope);
      page.set("switch");
      return;
    }
    void run({action:"open",scope},()=>{
      filter.set({...scope,group:"all"});
      page.set("deck");
    });
  }
  function review() {
    simulated.set(false);
    beforeReview = page();
    all.set(beforeReview==="home");
    page.set("review");
  }
  function home() {
    if (mode()==="practice") load("selected");
    else page.set("home");
  }
  function back() {
    if (busy()) return true;
    error.set("");
    switch(page()) {
      case "home": if (mode()==="selected") return false; load("selected"); break;
      case "inspect": page.set("deck"); break;
      case "review": page.set(beforeReview); break;
      case "confirm": simulate("cancel"); break;
      case "protect": page.set("settings"); break;
      case "filters": page.set(returnTo); break;
      case "switch": page.set("home"); break;
      default: home();
    }
    return true;
  }
  BackHandler.on("press",back);
  effect(()=>{
    const active = lifecycle()==="active";
    void Promise.resolve().then(()=>{
      if (!active) hidden.set(true);
      else if (mode()==="selected" && !busy()) {
        void run("load",()=>{
          if (state().scope.limit) filter.set({...state().scope,group:"all"});
          if (page()==="inspect" && !current()) page.set("home");
        });
      } else if (mode()!=="selected") hidden.set(false);
    });
  });
  const image = resource(()=>{
    if (state().current===null || mode()!=="selected" || hidden() || lifecycle()!=="active" || (page()!=="deck" && page()!=="inspect")) return null;
    return {revision:state().rev,index:state().current!};
  },async key=>{
    const data = await libraries.selected.preview(key.revision,key.index);
    return {...key,data};
  });
  const preview = () => {
    const entry = image();
    return !image.loading() && entry?.revision===state().rev && entry.index===state().current ? entry.data ?? "" : "";
  };
  async function decide(verdict:Verdict) {
    const index = state().current;
    if (index===null) return false;
    return run({action:"decide",index,verdict},()=>{
      const message = {mark:"Отмечено",keep:"Оставлено",skip:"Отложено"}[verdict];
      announce(current()?`${message}. ${state().cursor+1} из ${state().total}. ${current()!.name}`:message);
    },mode(),duration(motion.exit));
  }
  const undo = () => void run({action:"undo"},()=>announce("Решение отменено"));

  return <View class="flex-1 bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]">
    <If when={lifecycle()==="active"}>
      <View class="flex-1 w-full max-w-[560px] self-center px-5 pb-3 gap-2">
        <View class="flex-row items-center min-h-14 gap-2">
          <If when={page()==="home"} else={<Action label="Назад" tone="plain" press={back}/>}>
            <Title text="FileSwiper"/>
          </If>
          <View class="flex-1">
            <If when={page()==="deck"}>
              <Note text={`${title(state().scope.group,state().rows)} · ${Math.min(state().cursor+1,state().total)} из ${state().total}`}/>
            </If>
          </View>
          <If when={page()==="home"}><Action label="Настройки" tone="plain" press={()=>page.set("settings")}/></If>
          <If when={page()==="deck"}><Action label={`Отметки: ${count("mark",true)}`} tone="plain" press={review}/></If>
        </View>
        <Note text={mode()==="selected"?"Preview · Только просмотр":mode()==="demo"?"Демо · Учебные файлы":"Тренировка · 3 примера"}/>
        <If when={error()}>
          <Note text={error()}/>
          <Action label="Повторить" press={()=>retry?.()}/>
        </If>
        <If when={!hidden()}>
        <If when={page()==="home"}>
          <Scroll class="flex-1" contentClass="gap-3 py-2">
            <If when={state().rows.length} else={
              <View class="gap-3">
                <View class="h-48 rounded-[20px] bg-card overflow-hidden"><Sample index={0} family="photo"/></View>
                <Title text="Разберите файлы по одному"/>
                <Text class="text-base text-foreground">В тренировке смахните влево, чтобы отметить, вправо, чтобы оставить. Можно нажимать кнопки.</Text>
                <Note text="Личные файлы доступны только для просмотра. FileSwiper ничего не удаляет."/>
                <Action label="Выбрать файлы" tone="primary" disabled={busy()} press={()=>page.set("sources")}/>
                <Action label="Попробовать 3 примера" disabled={busy()} press={()=>load("practice")}/>
                <Action label="Демо на 20 файлах" tone="plain" disabled={busy()} press={()=>load("demo")}/>
              </View>
            }>
              <Title text={`К просмотру: ${remaining()}`}/>
              <If when={current()}>
                <Action label={`Продолжить: ${state().cursor+1} из ${state().total}`} tone="primary" press={()=>page.set("deck")}/>
              </If>
              <Action label={`Перемешать: ${Math.min(remaining(),filter().limit)}`} disabled={!remaining() || busy()}
                tone={current()?"quiet":"primary"} press={()=>start({...filter(),sort:"shuffle"})}/>
              <If when={count("mark")}><Action label={`Проверить отметки: ${count("mark")}`} press={review}/></If>
              <Action label="По месяцам" press={()=>groups("month")}/>
              <View class="flex-row gap-2">
                <Action grow label="Альбомы" press={()=>groups("albumKey")}/>
                <Action grow label="Типы файлов" press={()=>groups("family")}/>
              </View>
              <Row label="Фильтры и порядок" detail={filter().families.map(f=>families[f]).join(" · ")} press={()=>filters("all")}/>
              <Row label="История" detail={`Оставлено: ${count("keep")} · Отложено: ${count("skip")}`} press={()=>page.set("settings")}/>
              <Action label={mode()==="demo"?"Выйти из демо":"Выбрать ещё"} tone="plain" press={()=>mode()==="demo"?load("selected"):page.set("sources")}/>
            </If>
          </Scroll>
        </If>
        <If when={page()==="groups"}>
          <Groups rows={state().rows} by={by()} query={query()} search={s=>query.set(s)} select={filters}/>
        </If>
        <If when={page()==="protect"}>
          <Groups rows={state().rows} by="albumKey" query={query()} search={s=>query.set(s)} select={filters}
            protect={album=>void run({action:"protect",album})}/>
        </If>
        <If when={page()==="filters"}>
          <Filters rows={state().rows} scope={draft()} start={start}/>
        </If>
        <If when={page()==="switch"}>
          <Title text="Сменить подборку?"/>
          <Note text="У каждой подборки сохраняется своё место. Отметки общие."/>
          <Action label="Продолжить текущую" tone="primary" press={()=>page.set("deck")}/>
          <Action label="Сохранить и перейти" press={()=>start(draft())}/>
        </If>
        <If when={page()==="deck"}>
          <Progress done={state().cursor} total={state().total}/>
          <If when={current()} else={
            <Scroll class="flex-1" contentClass="gap-3">
              <Title text={mode()==="practice"?"Тренировка завершена":"Просмотр завершён"}/>
              <Note text="Файлы не изменены."/>
              <Text class="text-base text-foreground">{`Оставлено: ${count("keep",true)} · Отложено: ${count("skip",true)} · Отмечено: ${count("mark",true)}`}</Text>
              <If when={count("mark",true)}><Action label="Проверить отметки" tone="primary" press={review}/></If>
              <Action label="Назад на шаг" disabled={!state().canUndo || busy()} press={undo}/>
              <Action label="Готово" press={home}/>
            </Scroll>
          }>
            {item=><Deck item={item()} sample={mode()!=="selected"} content={preview()} busy={busy()} canUndo={state().canUndo}
              inspect={()=>{zoom.set(false);page.set("inspect");}} decide={decide} undo={undo}/>}
          </If>
        </If>
        <If when={page()==="inspect" ? current() : null}>
          {item=><View class="flex-1 gap-3">
            <Preview inspect item={item()} content={preview()} sample={mode()!=="selected"} zoom={zoom()}/>
            <Text class="text-xl font-semibold text-foreground">{item().name}</Text>
            <Note text={`${families[item().family]} · ${item().album} · ${title(item().month,[])} · ${size(item().size)}`}/>
            <If when={preview().startsWith("data:image/")}><Action label={zoom()?"Вписать":"Увеличить"} press={()=>zoom.set(!zoom())}/></If>
            <If when={mode()==="selected"}>
              <Note text="Выбранное приложение получит доступ на чтение только к этому файлу."/>
              <Action label="Открыть в другом приложении" disabled={busy()} press={()=>void run(`viewer:${item().index}`,()=>page.set(current()?"deck":"home"))}/>
            </If>
          </View>}
        </If>
        <If when={page()==="review"}>
          <Title text={`Отмечено: ${marks().length}`}/>
          <View class="flex-row gap-2">
            <Action grow label="За сеанс" selected={!all()} tone={!all()?"primary":"quiet"} press={()=>all.set(false)}/>
            <Action grow label="Все отметки" selected={all()} tone={all()?"primary":"quiet"} press={()=>all.set(true)}/>
          </View>
          <List class="flex-1" each={marks()} keyExtractor={r=>String(r.index)}>
            {row=><View class="py-3 gap-2 border-b border-border">
              <Text class="text-base font-semibold text-foreground">{row().name}</Text>
              <Note text={`${row().album} · ${size(row().size)}${row().uncertain?" · Нет подтверждения":row().protected?" · Защищено":row().family==="document"?" · Только черновик":""}`}/>
              <View class="flex-row gap-2">
                <Action grow label="Снять" disabled={busy() || row().uncertain} press={()=>void run({action:"edit",index:row().index,keep:false})}/>
                <Action grow label="Оставить" tone="keep" disabled={busy() || row().uncertain} press={()=>void run({action:"edit",index:row().index,keep:true})}/>
              </View>
            </View>}
          </List>
          <If when={state().canRestore}><Action label="Вернуть отметку" press={()=>void run({action:"restoreMark"})}/></If>
          <Note text="Это учебный черновик. Оригиналы не изменятся."/>
          <If when={state().unresolved}><Action label="Сверить учебные файлы" press={()=>void run({action:"recheck"})}/></If>
          <If when={candidates().length}>
            <Action label={`Учебная корзина: ${candidates().length}`} tone="primary"
              press={()=>void run({action:"prepare",indices:candidates().map(r=>r.index)},()=>page.set("confirm"))}/>
          </If>
          <Action label="Итоги" press={()=>page.set("receipt")}/>
        </If>
        <If when={page()==="confirm"}>
          <Title text="Учебная корзина"/>
          <Note text="Выберите результат имитации. Запрос к Android не отправляется."/>
          <Scroll class="flex-1" contentClass="gap-2">
            <Each of={candidates()}>{r=><Note text={`${r().name} · ${r().album} · ${size(r().size)}`}/>}</Each>
          </Scroll>
          <Action label="Отменить" press={()=>simulate("cancel")}/>
          <Action label="Оставить один без подтверждения" press={()=>simulate("interrupted")}/>
          <Action label="Подтвердить в демо" tone="primary" press={()=>simulate("approve")}/>
        </If>
        <If when={page()==="receipt"}>
          <Title text="Проверка завершена"/>
          <If when={simulated()}>
            <Text class="text-base text-foreground">{state().canceled?"Отменено. Отметки сохранены.":`В учебной корзине: ${state().confirmed} · Без подтверждения: ${state().unresolved}`}</Text>
            <Action label="К черновику" press={()=>{simulated.set(false);page.set("review");}}/>
          </If>
          <Note text={`В черновике: ${marks().length}. Файлы не изменены.`}/>
          <Action label="Готово" tone="primary" press={home}/>
        </If>
        <If when={page()==="settings"}>
          <Scroll class="flex-1" contentClass="gap-3">
            <Title text="Настройки"/>
            <If when={mode()==="selected"}><Action label="Доступ к файлам" press={()=>page.set("sources")}/></If>
            <Note text="История хранится на устройстве. Сброс истории не снимает отметки. Ни одно действие не удаляет файлы."/>
            <Note text={`Всего: ${state().rows.length} · Оставлено: ${count("keep")} · Отложено: ${count("skip")} · Отмечено: ${count("mark")}`}/>
            <If when={count("keep")}><Action label="Просмотреть оставленные" press={()=>filters("kept")}/></If>
            <If when={count("skip")}><Action label="Просмотреть отложенные" press={()=>filters("skipped")}/></If>
            <If when={state().trash}><Action label="Вернуть из учебной корзины" press={()=>void run({action:"resetDemo"})}/></If>
            <If when={state().rows.length}><Action label="Защита альбомов" press={()=>{query.set("");page.set("protect");}}/></If>
            <Action label="Очистить историю" press={()=>void run({action:"clearHistory"})}/>
            <Action label="Снять все отметки" disabled={!count("mark")} press={()=>void run({action:"discardMarks"})}/>
          </Scroll>
        </If>
        <If when={page()==="sources"}>
          <Scroll class="flex-1" contentClass="gap-3">
            <Title text="Выбор файлов"/>
            <Note text="Выберите тип, затем до 200 файлов в окне Android. Приложение сохранит доступ только для чтения, если источник разрешит. Вы сможете оставить или пропустить файл."/>
            <Each of={kinds}>{kind=>
              <Row label={families[kind()]} detail={`Выбрано: ${state().rows.filter(r=>r.family===kind()).length} · Только чтение`}
                press={()=>void run(`pick:${kind()}`,()=>{filter.set(defaults);page.set("home");})}/>
            }</Each>
            <If when={state().rows.length}>
              <Note text="При отключении сбросятся доступ и местная история выбранных файлов."/>
              <Action label="Отключить все файлы" disabled={busy()} press={()=>void run("disconnect",()=>page.set("home"))}/>
            </If>
            <Action label="Попробовать 3 примера" tone="plain" press={()=>load("practice")}/>
          </Scroll>
        </If>
        </If>
      </View>
    </If>
  </View>;
}

mount(App);
