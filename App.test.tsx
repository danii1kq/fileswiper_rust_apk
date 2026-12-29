import { expect, open, test } from "nsh/test";
import { swipe } from "./src/session";

test("жест требует достаточного горизонтального смещения", () => {
  expect(swipe(-89,0,300)).toBe(null);
  expect(swipe(-90,0,300)).toBe("mark");
  expect(swipe(145,120,300)).toBe(null);
  expect(swipe(144,0,600)).toBe("keep");
});

test("отпускание карточки меняет решение ровно один раз", async () => {
  const app = await open("./App.tsx",{width:390,height:820,reducedMotion:true});
  await app.waitFor("Попробовать 3 примера");
  await app.press("Попробовать 3 примера");
  await app.waitFor("id:card");
  await app.drag("id:card",{x:38,y:0});
  await app.waitFor("Все файлы · 1 из 3");
  await app.drag("id:card",{x:-150,y:0});
  await app.waitFor("Отметки: 1");
  await app.waitFor("Все файлы · 2 из 3");
  await app.drag("id:card",{x:150,y:0});
  await app.waitFor("Все файлы · 3 из 3");
  await app.press("Назад на шаг");
  await app.waitFor("Все файлы · 2 из 3");
});

test("тренировка: просмотр, возврат, черновик и итог", async () => {
  const app = await open("./App.tsx",{width:390,height:844,reducedMotion:true});
  await app.waitFor("Попробовать 3 примера");
  await app.press("Попробовать 3 примера");
  await app.waitFor("Закат на озере.jpg");
  await app.press("label:Подробнее");
  await app.waitFor("Закат на озере.jpg");
  expect(app.texts()).not.toContain("Отметить");
  await app.press("Назад");
  await app.press("Отметить");
  await app.waitFor("Портрет у окна.jpg");
  await app.press("Пропустить");
  await app.waitFor("Прогулка по парку.jpg");
  await app.press("Назад на шаг");
  await app.waitFor("Портрет у окна.jpg");
  await app.press("Оставить");
  await app.waitFor("Прогулка по парку.jpg");
  await app.press("Пропустить");
  await app.waitFor("Тренировка завершена");
  await app.press("Проверить отметки");
  await app.waitFor("Отмечено: 1");
  await app.press("Снять");
  await app.waitFor("Отмечено: 0");
  await app.press("Вернуть отметку");
  await app.waitFor("Отмечено: 1");
  await app.press("Итоги");
  await app.waitFor("В черновике: 1. Файлы не изменены.");
  await app.press("Готово");
  await app.waitFor("Выбрать файлы");
});

test("демо: продолжение не теряет позицию", async () => {
  const app = await open("./App.tsx",{width:360,height:800,colorScheme:"dark"});
  await app.waitFor("Демо на 20 файлах");
  await app.press("Демо на 20 файлах");
  await app.waitFor("Перемешать: 20");
  await app.press("Перемешать: 20");
  await app.waitFor("Все файлы · 1 из 20");
  await app.press("Оставить");
  await app.waitFor("Все файлы · 2 из 20");
  await app.press("Назад");
  await app.press("Продолжить: 2 из 20");
  await app.waitFor("Все файлы · 2 из 20");
  await app.press("Назад на шаг");
  await app.waitFor("Все файлы · 1 из 20");
});

test("месяцы, поиск, общие решения и защита альбома", async () => {
  const app = await open("./App.tsx",{width:390,height:900,reducedMotion:true});
  await app.waitFor("Демо на 20 файлах");
  await app.press("Демо на 20 файлах");
  await app.waitFor("По месяцам");
  await app.press("По месяцам");
  await app.waitFor("Апрель 2026");
  await app.press("Апрель 2026");
  await app.press("Показать: 1");
  await app.waitFor("Закат на озере.jpg");
  await app.press("Оставить");
  await app.waitFor("Просмотр завершён");
  await app.press("Готово");
  await app.press("Альбомы");
  await app.type("label:Поиск","Отпуск");
  await app.waitFor("Отпуск 2025");
  expect(app.texts()).not.toContain("Семья");
  await app.press("Назад");
  await app.press("Настройки");
  await app.press("Защита альбомов");
  await app.type("label:Поиск","Семья");
  await app.press("Семья");
  await app.waitFor("Снять защиту");
});

test("отмена и неподтверждённый исход сохраняют учебную отметку", async () => {
  const app = await open("./App.tsx",{width:390,height:844,reducedMotion:true});
  await app.waitFor("Попробовать 3 примера");
  await app.press("Попробовать 3 примера");
  await app.waitFor("Отметить");
  await app.press("Отметить");
  await app.waitFor("Отметки: 1");
  await app.press("Отметки: 1");
  await app.press("Учебная корзина: 1");
  await app.waitFor("Отменить");
  await app.press("Отменить");
  await app.waitFor("Отменено. Отметки сохранены.");
  await app.press("К черновику");
  await app.press("Учебная корзина: 1");
  await app.waitFor("Оставить один без подтверждения");
  await app.press("Оставить один без подтверждения");
  await app.waitFor("В учебной корзине: 0 · Без подтверждения: 1");
  await app.press("К черновику");
  expect(app.texts()).not.toContain("Учебная корзина: 1");
  await app.press("Сверить учебные файлы");
  await app.waitFor("Учебная корзина: 1");
});

test("на узком экране можно пройти тренировку кнопками", async () => {
  const app = await open("./App.tsx",{width:320,height:690,fontScale:1.3,reducedMotion:true});
  await app.waitFor("Попробовать 3 примера");
  await app.press("Попробовать 3 примера");
  await app.waitFor("Оставить");
  for (const name of ["Отметить","Оставить","Пропустить"]) {
    const bounds = app.layout(`label:${name}`);
    expect((bounds?.height ?? 0) >= 48).toBe(true);
    expect(bounds?.clipped).toBe(false);
  }
  await app.setLifecycle("background");
  expect(app.texts()).not.toContain("Закат на озере.jpg");
  await app.setLifecycle("active");
  await app.waitFor("Закат на озере.jpg");
});

test("источники открываются без запроса и без выбранных файлов", async () => {
  const app = await open("./App.tsx",{width:390,height:844});
  await app.waitFor("Выбрать файлы");
  await app.press("Выбрать файлы");
  await app.waitFor("Выбор файлов");
  for (const type of ["Фото","Видео","Аудио","Документы"]) expect(app.texts()).toContain(type);
  expect(app.texts()).not.toContain("Отключить все файлы");
  await app.press("Назад");
  await app.waitFor("Выбрать файлы");
});
