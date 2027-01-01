import {test, after} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {build} from 'esbuild'
import {chromium} from 'playwright-core'

const bundle=await build({
  stdin:{contents:'export {fixture} from "../src/test/fixture"; export {controller} from "../src/controller"',resolveDir:process.cwd()},
  write:false,format:"esm",bundle:true,
})
const {fixture,controller}=await import("data:text/javascript;base64,"+Buffer.from(bundle.outputFiles[0].contents).toString("base64"))
const browser=await chromium.launch({executablePath:process.env.CHROME_PATH})
after(()=>browser.close())

async function setup(t,{width=390,height=820,dark=false,font=1,reduced=true,screenshot=false,extra=[]}={}) {
  const page=await browser.newPage({viewport:{width,height},hasTouch:true})
  page.setDefaultTimeout(3500)
  page.setDefaultNavigationTimeout(15000)
  const errors=[]
  page.on("pageerror",err=>errors.push(err.message))
  page.on("request",r=>{ if(r.url().startsWith("http"))errors.push(r.url()) })
  t.after(async()=>{await page.close();assert.deepEqual(errors,[])})
  const source=fixture(extra)
  if (screenshot) {
    const run=source.run
    source.run=async(...args)=>{
      const state=JSON.parse(await run(...args))
      if (state.current) {
        state.current.name="Screenshot_20261230-132737_Chrome_This_is_a_very_long_window_title.png"
        state.current.album="Pictures/Screenshots"
      }
      return JSON.stringify(state)
    }
  }
  if (process.env.SAMPLE_PNG) {
    const image="data:image/png;base64,"+readFileSync(process.env.SAMPLE_PNG).toString("base64")
    const second=process.env.NEXT_SAMPLE?"data:image/jpeg;base64,"+readFileSync(process.env.NEXT_SAMPLE).toString("base64"):null
    source.preview=async (_,index)=>index===0?image:index===1?second:null
    const inspect=source.inspect
    source.inspect=async (rev,index,n)=>index===0?JSON.stringify({kind:"image",data:image,pages:1}):inspect(rev,index,n)
  }
  let model
  const app=controller(source,m=>{
    model=m
    void page.evaluate(data=>window.dispatchEvent(new MessageEvent("message",{data})),JSON.stringify({...m,font,dark,reduced})).catch(()=>{})
  },()=>{})
  await page.exposeFunction("native",async raw=>{
    if(raw==="ready") return app.resume()
    const c=JSON.parse(raw)
    if (c.action!=="cover") return app.receive(c)
    const image=await app.cover(c)
    await page.evaluate(data=>window.dispatchEvent(new MessageEvent("message",{data})),
      JSON.stringify({cover:true,index:c.index,period:c.period,rev:c.rev,image}))
  })
  await page.addInitScript(()=>{window.nsh={postMessage:data=>window.native(data)}})
  await page.goto(new URL("dist/index.html",import.meta.url).href)
  const click=name=>page.getByRole("button",{name,exact:typeof name==="string"}).first().click()
  const see=text=>page.getByText(text,{exact:true}).first().waitFor()
  const shot=async name=>{
    if (process.env.SHOTS) {
      await page.waitForTimeout(500)
      await page.screenshot({path:process.env.SHOTS+"/"+name+".png"})
    }
  }
  await see("Январь 2026")
  return {page,app,click,see,shot,model:()=>model}
}

test("Screenshot names never push decision buttons off screen",async t=>{
  const {page,click,shot}=await setup(t,{width:320,height:640,font:1.3,screenshot:true})
  await click(/^Январь/)
  await page.locator(".metadata").waitFor()
  await shot("long-name")
  for (const name of ["Убрать","Отменить шаг","Оставить","Показать в папке"]) {
    const b=await page.getByRole("button",{name,exact:true}).boundingBox()
    assert.ok(b.x>=0 && b.x+b.width<=320 && b.y+b.height<=640 && b.height>=48,name+" "+JSON.stringify(b))
  }
  await click("Оставить")
  await click("Отменить шаг")
  await click("Убрать")
  await click("К удалению: 1")
})
test("Buttons immediately fly left and right, undo returns from that side",async t=>{
  const {page,click,see,model}=await setup(t,{reduced:false})
  await click(/^Январь/)
  await see("1 января 2026")
  await see("08:42:17")
  for(const [label,side,verdict] of [["Убрать",-1,"mark"],["Оставить",1,"keep"]]) {
    const path=await page.getByRole("button",{name:label,exact:true}).evaluate(button=>{
      button.click()
      const motion=document.querySelector(".preview").getAnimations().find(a=>a.effect.getKeyframes().at(-1).transform)
      const frames=motion.effect.getKeyframes()
      return {x:new DOMMatrix(frames.at(-1).transform).m41,duration:motion.effect.getTiming().duration}
    })
    assert.ok(path.x*side>390)
    assert.ok(path.duration>=110 && path.duration<=180)
    await see("15 января 2026")
    await see("17:30:06")
    assert.equal(model().state.markCount,side<0?1:0)
    await click("Отменить шаг")
    await see("Первый.jpg")
    assert.equal(await page.locator(".deck").getAttribute("data-undo"),verdict)
    await page.locator(".front").evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)))
  }
})
test("Drag exposes the next card, shows direction and can be reversed before release",async t=>{
  const {page,click,see,model,shot}=await setup(t,{reduced:false,dark:true})
  await click(/^Январь/)
  await see("Первый.jpg")
  if(process.env.NEXT_SAMPLE) await page.locator(".behind img.original").waitFor()
  await page.mouse.move(195,340)
  await page.mouse.down()
  await page.mouse.move(74,355,{steps:10})
  await page.locator('.deck[data-ready="mark"]').waitFor()
  await shot("swipe-left")
  await page.mouse.move(306,335,{steps:14})
  await page.locator('.deck[data-ready="keep"]').waitFor()
  await shot("swipe-right")
  await page.mouse.move(199,340,{steps:12})
  await page.mouse.up()
  await page.locator(".deck:not([data-ready])").waitFor()
  assert.equal(model().state.cursor,0)
  assert.equal(model().state.markCount,0)
  assert.equal(model().page,"deck")
})
test("Month selection, swipe threshold, undo, folder, native viewer, progress",async t=>{
  const {page,app,click,see,model,shot}=await setup(t,{reduced:false})
  if(process.env.SAMPLE_PNG) await page.locator(".album-photo").first().waitFor()
  const track=page.locator(".album .meter").first()
  assert.equal(await track.locator(":scope > span:nth-child(2)").evaluate(el=>getComputedStyle(el).display),"none")
  await shot("months-light")
  await click(/^Январь 2026/)
  await see("Первый.jpg")
  const stage=page.getByRole("button",{name:/Просмотреть:/})
  const drag=async dx=>{
    const box=await stage.boundingBox()
    const x=box.x+box.width/2,y=box.y+box.height/2
    await page.mouse.move(x,y)
    await page.mouse.down()
    await page.mouse.move(x+dx,y,{steps:12})
    await page.mouse.up()
  }
  await shot("deck-light")
  if (process.env.SHOTS) {
    await page.evaluate(()=>document.documentElement.classList.add("dark"))
    await shot("deck-dark")
    await page.evaluate(()=>document.documentElement.classList.remove("dark"))
  }
  await drag(-34)
  await see("Первый.jpg")
  await drag(-150)
  await see("Второй.mp4")
  assert.equal(model().state.markCount,1)
  await click("Отменить шаг")
  await see("Первый.jpg")
  await click("Показать в папке")
  await click("Просмотреть файл")
  assert.equal(model().page,"inspect")
  app.back()
  await see("Первый.jpg")
  await drag(145)
  await see("Второй.mp4")
  await click("Назад")
  await see("1 из 2")
  await see("50%")
  await shot("progress")
  await page.waitForTimeout(250)
  const fill=await track.evaluate(el=>{
    const rect=el.getBoundingClientRect()
    return (el.firstElementChild.getBoundingClientRect().right-rect.left)/rect.width
  })
  assert.ok(Math.abs(fill-.5)<.01)
  assert.equal(model().state.markCount,0)
})
test("Touch cancellation, vertical drift, short flick and immediate second swipe",async t=>{
  const {page,click,see,model}=await setup(t,{reduced:false})
  await click(/^За всё время/)
  await see("Первый.jpg")
  const cdp=await page.context().newCDPSession(page)
  const touch=(type,x,y)=>cdp.send("Input.dispatchTouchEvent",{type,touchPoints:x?[{x,y}]:[]})
  await touch("touchStart",180,260)
  await touch("touchMove",60,266)
  await touch("touchCancel")
  assert.equal(model().state.cursor,0)
  await touch("touchStart",180,260)
  await touch("touchMove",180,280)
  await touch("touchMove",25,286)
  await touch("touchEnd")
  await see("Второй.mp4")
  await touch("touchStart",180,260)
  await touch("touchMove",249,264)
  await touch("touchEnd")
  await see("Третий.pdf")
  assert.equal(model().state.cursor,2)
  assert.equal(model().state.markCount,1)
})
test("Material chips, sorting sheet, empty filter and reset",async t=>{
  const {page,click,see,model,shot}=await setup(t,{dark:true})
  await shot("months-dark")
  await click("Видео")
  await see("Январь 2026")
  await click("Фильтры")
  await see("Сортировка файлов")
  await shot("filters-dark")
  await page.getByText("Сначала новые",{exact:true}).click()
  await see("Январь 2026")
  assert.equal(model().state.sort,"newest")
  assert.equal(model().state.family,"video")
  await click("Все файлы")
  await click("Аудио")
  await click("Сбросить фильтры")
  await see("Ноябрь 2025")
})
test("Combined types and shuffle apply to both launch points",async t=>{
  const {click,model,shot,see}=await setup(t,{dark:true})
  assert.equal(model().state.sort,"oldest")
  await click("Видео")
  await click("Фото")
  await click("Случайно")
  assert.equal(model().state.family,"photo,video")
  assert.equal(model().state.sort,"shuffle")
  assert.equal(model().groups[0].count,2)
  await shot("shuffle")
  for (const label of [/^За всё время/,/^Январь 2026/]) {
    await click(label)
    await see("Второй.mp4")
    assert.equal(model().state.sort,"shuffle")
    assert.equal(model().state.total,2)
    await click("Назад")
  }
  await click("Случайно")
  assert.equal(model().state.sort,"oldest")
})
test("A last keep finishes its flight before the monthly review, with no automatic trash",async t=>{
  const {page,click,see,model}=await setup(t,{reduced:false})
  await click(/^Январь/)
  await click("Убрать")
  await see("Второй.mp4")
  await click("Оставить")
  await see("Продолжить")
  assert.equal(model().page,"review")
  assert.equal(model().state.confirmed,undefined)
  assert.deepEqual(model().state.marks.map(x=>x.index),[0])
  await click("Назад")
  await see("Всё просмотрено")
  await click("Отменить шаг")
  await see("Второй.mp4")
  assert.equal(await page.locator(".deck").getAttribute("data-undo"),"keep")
})
test("Review and native confirmation boundary",async t=>{
  const {app,click,see,model,shot}=await setup(t)
  await click(/^За всё время/)
  await click("Убрать")
  await see("Второй.mp4")
  await click("К удалению: 1")
  await see("Продолжить")
  await shot("review-light")
  await click("Просмотреть Первый.jpg")
  assert.equal(model().inspected.index,0)
  assert.equal(model().state.current.index,1)
  app.back()
  await see("Продолжить")
  await click("Оставить Первый.jpg")
  await see("Второй.mp4")
  await click("Убрать")
  await see("Третий.pdf")
  await click("К удалению: 1")
  await click("Продолжить")
  assert.equal(model().page,"confirm")
  await app.receive({action:"confirm",rev:model().state.rev})
  assert.equal(model().page,"confirm")
  await app.confirm()
  await see("В корзине: 1")
  await click("Готово")
  await see("Январь 2026")
})
test("Video playback keeps decision controls and returns to the same file",async t=>{
  const {app,page,click,see,model}=await setup(t)
  await click(/^Январь/)
  await click("Оставить")
  await see("Второй.mp4")
  await click("Воспроизвести: Второй.mp4")
  await page.locator(".player-rail").waitFor()
  assert.equal(model().playing,true)
  await page.setViewportSize({width:390,height:155})
  const box=await page.getByRole("button",{name:"Оставить",exact:true}).boundingBox()
  assert.ok(box.y>=0 && box.y+box.height<=155)
  app.back()
  await see("Второй.mp4")
  await click("Воспроизвести: Второй.mp4")
  await click("Убрать")
  await see("Продолжить")
  assert.equal(model().page,"review")
  assert.equal(model().playing,false)
  assert.equal(model().state.marks[0].index,1)
  await click("Назад")
  await see("Всё просмотрено")
})
test("Read-only card, folder unavailable and completion",async t=>{
  const {click,see}=await setup(t)
  await click(/^Декабрь/)
  await click("Пропуск")
  await see("Всё просмотрено")
  await click("Выбрать другой месяц")
  await click(/^Без даты/)
  await see("Без даты")
  await click("Показать в папке")
  await see("Не удалось открыть папку. Проверьте доступ к файлу и наличие проводника.")
  await click("Оставить")
  await see("Всё просмотрено")
})
for(const [width,height,font] of [[320,640,1.3],[740,360,1]])test("Controls at "+width,async t=>{
  const {page,click,see,shot}=await setup(t,{width,height,font,dark:true})
  await click(/^За всё время/)
  await see("Первый.jpg")
  await shot("deck-"+width)
  for (const name of ["Оставить","Убрать","Показать в папке","Отменить шаг"]) {
    const box=await page.getByRole("button",{name,exact:true}).boundingBox()
    assert.ok(box.height>=48 && box.width>=48 && box.x>=0 && box.x+box.width<=width && box.y+box.height<=height,name)
  }
})

test("Review restores the tapped row after inspecting a finished month",async t=>{
  const extra=Array.from({length:18},(_,i)=>({
    name:"Screenshot_Chrome_20260215_133700_Long_Name_"+i+".png",index:i+5,month:"2026-02",
    family:"photo",album:"Screenshots",date:null,size:"2000000",canMark:true
  }))
  const {app,page,model,click,shot,see}=await setup(t,{dark:true,width:320,height:640,font:1.3,extra})
  await click(/^Февраль/)
  for (const r of extra) await app.receive({action:"mark",index:r.index,rev:model().state.rev})
  await see("Продолжить")
  const last=page.getByRole("button",{name:"Просмотреть "+extra.at(-1).name})
  await last.scrollIntoViewIfNeeded()
  const top=await page.locator(".scroll").evaluate(node=>node.scrollTop)
  assert.ok(top>0)
  await last.click()
  assert.equal(model().inspected.index,22)
  assert.equal(model().state.current,null)
  app.back()
  await see("Продолжить")
  assert.equal(await page.locator(".scroll").evaluate(node=>node.scrollTop),top)
  await shot("review-narrow")
  await click("Оставить "+extra.at(-1).name)
  assert.equal(model().state.scopeCount,17)
})

test("Continue restores a shuffled month after another filter and global review",async t=>{
  const {click,see,shot,model,app}=await setup(t,{dark:true})
  await click("Случайно")
  await click(/^Январь/)
  await see("Второй.mp4")
  await click("Убрать")
  await see("Первый.jpg")
  await click("Назад")
  await click("Аудио")
  await click("К удалению: 1")
  await see("Продолжить")
  await click("Назад")
  await app.resume()
  await shot("resume-dark")
  await click(/^Продолжить/)
  await see("Первый.jpg")
  assert.equal(model().state.period,"2026-01")
  assert.equal(model().state.sort,"shuffle")
  await click("Оставить")
  await see("Продолжить")
  assert.equal(model().state.resume,null)
})

test("Short drag shows no ready cue, hold cancels, double tap commits once",async t=>{
  const {page,click,see,model}=await setup(t,{reduced:false})
  await click(/^За всё время/)
  await see("Первый.jpg")
  const cue=await page.locator(".preview").evaluate(card=>{
    const start=performance.now()
    const fire=(type,x,dt)=>{
      const e=new PointerEvent(type,{bubbles:true,pointerId:1,isPrimary:true,clientX:x,clientY:200})
      Object.defineProperty(e,"timeStamp",{value:start+dt})
      card.dispatchEvent(e)
    }
    card.setPointerCapture=()=>{}
    fire("pointerdown",150,0)
    fire("pointermove",200,40)
    const ready=document.querySelector(".deck").dataset.ready
    fire("pointerup",200,140)
    return ready
  })
  assert.equal(cue,undefined)
  assert.equal(model().state.cursor,0)
  await page.getByRole("button",{name:"Убрать",exact:true}).evaluate(b=>{b.click();b.click()})
  await see("Второй.mp4")
  assert.equal(model().state.cursor,1)
})
