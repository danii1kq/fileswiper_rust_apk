import { expect, open, test } from "nsh/test";
import { fileCount, periodName, size, swipe } from "./src/session";

const entry="./src/test/ReviewApp.tsx";
const phone={width:390,height:844,reducedMotion:true};
async function deck(options:Parameters<typeof open>[1]=phone,period="all") {
  const app=await open(entry,options);
  await app.waitFor("За всё время");
  await app.press(`id:period-${period}`);
  return app;
}

test("размеры и пороги свайпа",()=>{
  expect(size(1520000000)).toBe("1,5 ГБ");
  expect(periodName("unknown")).toBe("Без даты");
  expect([1,3,11,14,21].map(fileCount).join(", ")).toBe("1 файл, 3 файла, 11 файлов, 14 файлов, 21 файл");
  expect(swipe(95,0,390)).toBe(null);
  expect(swipe(-180,150,390)).toBe(null);
  expect(swipe(-180,0,390)).toBe("mark");
  expect(swipe(180,0,390)).toBe("keep");
});

test("без разрешения видны только варианты доступа",async()=>{
  const app=await open("./App.tsx",phone);
  await app.waitFor("Дать доступ ко всем файлам");
  expect(app.texts()).not.toContain("Демо на 20 файлах");
  expect(app.texts()).not.toContain("Порядок и доступ");
  expect(app.layout("label:Выбрать вручную")?.clipped).toBe(false);
  await app.press("Дать доступ ко всем файлам");
  await app.waitFor("Не удалось открыть разрешения. Проверьте настройки Android.");
  await app.press("Выбрать вручную");
  await app.waitFor("Не удалось прочитать файлы. Выберите до 200 файлов за раз.");
});

test("сначала выбор месяца без фотографий, затем только файлы этого месяца",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Январь 2026");
  expect(app.texts()).toContain("2 файла  ·  38 МБ");
  expect(app.texts()).not.toContain("Первый.jpg");
  await app.press("Январь 2026");
  await app.waitFor("Первый.jpg");
  await app.press("Оставить");
  await app.waitFor("Второй.mp4");
  await app.press("label:К месяцам");
  await app.waitFor("Осталось: 1");
  await app.press("Январь 2026");
  await app.waitFor("Второй.mp4");
  await app.press("Оставить");
  await app.waitFor("Всё просмотрено");
  await app.press("Выбрать другой месяц");
  await app.waitFor("Декабрь 2025");
  await app.press("Декабрь 2025");
  await app.waitFor("Третий.pdf");
});

test("проводник открывается из карточки и просмотра без изменения отметок",async()=>{
  const app=await deck();
  await app.waitFor("Первый.jpg");
  await app.press("Убрать");
  await app.waitFor("Второй.mp4");
  await app.press("label:Показать в папке");
  await app.waitFor("Второй.mp4");
  expect(app.texts()).toContain("1");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Воспроизвести видео");
  await app.press("label:Показать в папке");
  await app.waitFor("Воспроизвести видео");
  expect(app.texts()).not.toContain("Не удалось открыть папку. Проверьте доступ к файлу и наличие проводника.");
  await app.press("label:Назад");
  await app.waitFor("Второй.mp4");
});

test("при отсутствии проводника файл остаётся доступен",async()=>{
  const app=await deck(phone,"unknown");
  await app.waitFor("Архив.zip");
  await app.press("label:Показать в папке");
  await app.waitFor("Не удалось открыть папку. Проверьте доступ к файлу и наличие проводника.");
  await app.press("Оставить");
  await app.waitFor("Всё просмотрено");
});

test("защита от короткого жеста и отмена",async()=>{
  const app=await deck();
  await app.waitFor("Первый.jpg");
  expect(app.texts()).not.toContain("Сначала крупные");
  await app.drag("id:card",{x:38,y:0});
  await app.waitFor("Первый.jpg");
  await app.drag("id:card",{x:-165,y:0});
  await app.waitFor("Второй.mp4");
  await app.press("label:Отменить шаг");
  await app.waitFor("Первый.jpg");
  await app.drag("id:card",{x:170,y:0});
  await app.waitFor("Второй.mp4");
});

test("подсказки при перетаскивании и отмена работают с анимацией",async()=>{
  const app=await deck({...phone,reducedMotion:false});
  await app.waitFor("Первый.jpg");
  await app.dragAndHold("id:card",{x:-166,y:0});
  await app.waitFor("К удалению");
  expect(app.texts()).toContain("Первый.jpg");
  expect(app.texts()).toContain("0");
  await app.drop();
  await app.waitFor("Второй.mp4");
  expect(app.texts()).toContain("1");
  await app.press("label:Отменить шаг");
  await app.waitFor("Первый.jpg");
  expect(app.texts()).toContain("0");
  await app.dragAndHold("id:card",{x:166,y:0});
  expect(app.count("text:Оставить")).toBe(2);
  await app.drop();
  await app.waitFor("Второй.mp4");
  expect(app.texts()).toContain("0");
});

test("кнопка папки доступна при крупном шрифте и на узком экране",async()=>{
  const app=await deck({width:320,height:640,fontScale:1.3,reducedMotion:true});
  await app.waitFor("Первый.jpg");
  for (const page of ["deck","viewer"]) {
    if (page==="viewer") {
      await app.press("label:Просмотреть файл");
      await app.waitFor("Увеличить");
    }
    const bounds=app.layout("label:Показать в папке");
    expect(bounds?.clipped).toBe(false);
    expect((bounds?.width ?? 0)>=48 && (bounds?.height ?? 0)>=48).toBe(true);
  }
});

test("отмена подтверждения и снятие отметки сохраняют оригинал",async()=>{
  const app=await deck();
  await app.waitFor("Убрать");
  await app.press("Убрать");
  await app.waitFor("Второй.mp4");
  await app.press("id:tray");
  await app.waitFor("К удалению");
  await app.press("Продолжить");
  await app.waitFor("Переместить в корзину");
  await app.press("Отмена");
  await app.waitFor("К удалению");
  await app.press("label:Оставить Первый.jpg");
  await app.waitFor("Второй.mp4");
  expect(app.texts()).toContain("0");
});

test("подтверждение отправляет ровно проверенный список",async()=>{
  const app=await deck({...phone,colorScheme:"dark"});
  await app.waitFor("Убрать");
  await app.press("Убрать");
  await app.waitFor("Второй.mp4");
  await app.press("Убрать");
  await app.waitFor("Пропуск");
  await app.press("id:tray");
  await app.waitFor("38 МБ");
  await app.press("Продолжить");
  await app.waitFor("Переместить в корзину");
  await app.press("Переместить в корзину");
  await app.waitFor("В корзине: 2");
  await app.press("Готово");
  await app.waitFor("Выберите месяц");
});

test("узкий экран, крупный текст и скрытие в фоне",async()=>{
  const app=await deck({width:320,height:690,fontScale:1.3,reducedMotion:true});
  await app.waitFor("Первый.jpg");
  for (const name of ["Оставить","Убрать","Отменить шаг"]) {
    const bounds=app.layout(`label:${name}`);
    expect((bounds?.height ?? 0)>=48).toBe(true);
    expect(bounds?.clipped).toBe(false);
  }
  await app.setLifecycle("background");
  expect(app.texts()).not.toContain("Первый.jpg");
  await app.setLifecycle("active");
  await app.waitFor("Первый.jpg");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Увеличить");
  await app.press("Увеличить");
  await app.waitFor("Вписать");
  await app.press("label:Назад");
  await app.waitFor("Убрать");
});

test("тип и порядок применяются вместе до выбора месяца",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Январь 2026");
  await app.press("label:Фильтры");
  await app.waitFor("Тип файлов");
  await app.press("Видео");
  await app.press("Сначала новые");
  await app.press("Показать месяцы");
  await app.waitFor("Видео  ·  сначала новые");
  await app.waitFor("Январь 2026");
  expect(app.texts()).not.toContain("Декабрь 2025");
  await app.press("Январь 2026");
  await app.waitFor("Второй.mp4");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Воспроизвести видео");
  await app.press("Воспроизвести видео");
  await app.waitFor("Коснитесь плеера для управления");
  await app.press("label:Назад");
  await app.waitFor("Второй.mp4");
});

test("сброс пустого фильтра и отмена выбора",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Фильтры");
  await app.press("Фильтры");
  await app.waitFor("Аудио");
  await app.press("Аудио");
  await app.press("Показать месяцы");
  await app.waitFor("Сбросить фильтры");
  await app.press("Сбросить фильтры");
  await app.waitFor("Декабрь 2025");
  await app.press("Фильтры");
  await app.waitFor("Фото");
  await app.press("Фото");
  await app.press("label:Назад");
  await app.waitFor("Все файлы  ·  сначала крупные");
});

test("встроенный просмотр PDF, текста и неизвестного формата",async()=>{
  const app=await deck(phone,"2025-12");
  await app.waitFor("Третий.pdf");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Страница 1 из 2");
  await app.press("label:Следующая страница");
  await app.waitFor("Страница 2 из 2");
  await app.press("label:Предыдущая страница");
  await app.waitFor("Страница 1 из 2");
  await app.press("label:Назад");
  await app.press("label:К месяцам");
  await app.waitFor("Ноябрь 2025");
  await app.press("Ноябрь 2025");
  await app.waitFor("Заметка.txt");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Текст заметки");
  expect(app.texts()).toContain("Показаны первые 128 КБ текста.");
  await app.press("label:Назад");
  await app.press("label:К месяцам");
  await app.waitFor("Без даты");
  await app.press("Без даты");
  await app.waitFor("Архив.zip");
  await app.press("label:Просмотреть файл");
  await app.waitFor("Просмотр недоступен");
});

test("в альбомной ориентации карточка и кнопки помещаются вместе",async()=>{
  const app=await deck({width:740,height:360,reducedMotion:true});
  await app.waitFor("Первый.jpg");
  const stage=app.layout("id:card");
  const keep=app.layout("label:Оставить");
  expect(stage?.clipped).toBe(false);
  expect((stage?.height ?? 0)>160).toBe(true);
  expect(keep?.clipped).toBe(false);
  await app.press("Оставить");
  await app.waitFor("Второй.mp4");
});

test("экран доступа помещается на небольшом телефоне",async()=>{
  const app=await open("./App.tsx",{width:360,height:640,colorScheme:"dark",reducedMotion:true});
  await app.waitFor("Дать доступ ко всем файлам");
  expect(app.layout("label:Дать доступ ко всем файлам")?.clipped).toBe(false);
  expect(app.layout("label:Выбрать вручную")?.clipped).toBe(false);
});

test("ручной пропуск не добавляет файл в корзину",async()=>{
  const app=await deck(phone,"2025-12");
  await app.waitFor("Пропуск");
  await app.drag("id:card",{x:-160,y:0});
  await app.waitFor("Всё просмотрено");
  expect(app.texts()).not.toContain("Проверить список");
  await app.press("Отменить шаг");
  await app.waitFor("Третий.pdf");
});
