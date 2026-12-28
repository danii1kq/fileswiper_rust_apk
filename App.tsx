import { mount, signal, Text, View } from "nsh";
import { Counter } from "fileswiper-native";

function App() {
  const counter = new Counter();
  const count = signal(counter.count);

  return (
    <View class="flex-1 bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]">
      <View class="flex-1 w-full max-w-[440px] self-center p-6">
        <View class="flex-1 items-center justify-center gap-2">
          <Text class="text-lg font-semibold text-muted-foreground">Счётчик</Text>
          <Text class="text-7xl font-semibold text-foreground">{count()}</Text>
        </View>
        <View class="flex-row gap-3">
          <View
            role="button"
            onPress={() => count.set(counter.reset())}
            class="flex-1 min-h-14 items-center justify-center rounded-2xl bg-secondary active:opacity-70"
          >
            <Text class="text-base font-semibold text-secondary-foreground">Сбросить</Text>
          </View>
          <View
            role="button"
            accessibilityLabel="Увеличить на один"
            onPress={() => count.set(counter.increment())}
            class="flex-1 min-h-14 items-center justify-center rounded-2xl bg-blue-600 active:bg-blue-700"
          >
            <Text class="text-xl font-semibold text-white">+1</Text>
          </View>
        </View>
      </View>
    </View>
  );
}

mount(App);
