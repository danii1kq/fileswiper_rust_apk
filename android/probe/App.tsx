import { Image, mount, Scroll, signal, Text, View } from "nsh";
import {
  Probe,
  type AccessCapability,
  type BootstrapInfo,
  type DraftReview,
  type MediaCapability,
  type SafCapability,
  type TrashOutcome,
} from "fileswiper-probe";

function ProbeButton(props: {
  label: string;
  onPress: () => void;
  primary?: boolean;
}) {
  if (props.primary) {
    return (
      <View
        role="button"
        accessibilityLabel={props.label}
        onPress={props.onPress}
        class="min-h-12 items-center justify-center rounded-xl bg-blue-600 px-4 active:opacity-70"
      >
        <Text class="text-base font-semibold text-white">{props.label}</Text>
      </View>
    );
  }
  return (
    <View
      role="button"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class="min-h-12 items-center justify-center rounded-xl bg-secondary px-4 active:opacity-70"
    >
      <Text class="text-base font-semibold text-secondary-foreground">
        {props.label}
      </Text>
    </View>
  );
}

function Section(props: { title: string; body: string }) {
  return (
    <View class="gap-1 rounded-xl bg-secondary p-3">
      <Text class="text-sm font-semibold text-foreground">{props.title}</Text>
      <Text class="text-xs text-muted-foreground">{props.body}</Text>
    </View>
  );
}

function App() {
  const probe = new Probe();

  const runtime = signal("Starting probe...");
  const supported = signal(false);
  const accessStatus = signal("unknown");
  const accessDetail = signal("");
  const mediaTitle = signal("No fixture selected");
  const mediaDetail = signal("Run FileSwiper Fixtures on a disposable emulator before selecting an original.");
  const thumbUrl = signal("");
  const draftReady = signal(false);
  const draftHeadline = signal("Not marked");
  const draftDetail = signal("Mark records a local intent only. Nothing system-side happens until Continue.");
  const outcomeTitle = signal("No trash request yet");
  const outcomeSummary = signal("");
  const outcomeDetail = signal("");
  const safTitle = signal("No document selected");
  const safDetail = signal("ACTION_OPEN_DOCUMENT with a temporary read grant only. Removal stays disabled.");
  const safThumb = signal("");
  const errorText = signal("");
  const busy = signal(false);

  function applyBootstrap(info: BootstrapInfo) {
    runtime.set(info.runtimeSummary);
    supported.set(info.supported);
    accessStatus.set(info.accessStatus);
    accessDetail.set(info.accessDetail);
    if (info.recoveryPresent) {
      outcomeTitle.set("Journal recovery: " + info.recoveryDecision);
      outcomeSummary.set(
        "callback=" +
          info.recoveryCallback +
          ", observed=" +
          info.recoveryObserved +
          " - " +
          info.recoverySummary,
      );
      outcomeDetail.set("Loaded from the private journal at startup without replaying any request.");
    }
  }

  function applyAccess(cap: AccessCapability) {
    accessStatus.set(cap.status);
    accessDetail.set(cap.detail + " (sdk " + cap.sdk + ", " + cap.permission + ")");
  }

  function applyMedia(cap: MediaCapability) {
    mediaTitle.set(cap.summary);
    mediaDetail.set(cap.detail);
    thumbUrl.set(cap.thumbDataUrl);
  }

  function applyDraft(review: DraftReview) {
    draftReady.set(review.canContinue);
    draftHeadline.set(review.headline);
    draftDetail.set(review.detail);
  }

  function applyOutcome(outcome: TrashOutcome) {
    if (!outcome.present) {
      outcomeTitle.set("No recorded request");
      outcomeSummary.set(outcome.summary);
      outcomeDetail.set(outcome.detail);
      return;
    }
    outcomeTitle.set(
      "Decision: " +
        outcome.decision +
        " | callback=" +
        outcome.callback +
        ", observed=" +
        outcome.observed +
        (outcome.recovered ? " (recovered)" : ""),
    );
    outcomeSummary.set(outcome.summary);
    outcomeDetail.set(outcome.detail + " Request " + outcome.requestId + ".");
  }

  function applySaf(cap: SafCapability) {
    safTitle.set(cap.title + " [" + cap.decision + "]");
    safDetail.set(
      "removalEnabled=" +
        cap.removalEnabled +
        ", providerAllowsDelete=" +
        cap.providerAllowsDelete +
        ", readOnly=" +
        cap.readOnly +
        ", virtual=" +
        cap.virtualDoc +
        ", persistableGrantTaken=" +
        cap.persistableGrantTaken +
        ". " +
        cap.detail,
    );
    safThumb.set(cap.thumbDataUrl);
  }

  async function run(task: () => Promise<void>) {
    if (busy()) return;
    busy.set(true);
    errorText.set("");
    try {
      await task();
    } catch (e) {
      const message = String(e);
      errorText.set(message.length > 240 ? message.slice(0, 240) : message);
    } finally {
      busy.set(false);
    }
  }

  async function loadStartup() {
    const info = await probe.bootstrap();
    applyBootstrap(info);
    const current = await probe.refreshAccess();
    applyAccess(current);
  }

  function onGrantAccess() {
    void run(async () => {
      applyAccess(await probe.grantAccess());
    });
  }

  function onPrepareFixture() {
    void run(async () => {
      applyMedia(await probe.prepareFixture());
      draftReady.set(false);
      draftHeadline.set("Not marked");
      draftDetail.set("Mark records a local intent only. Nothing system-side happens until Continue.");
    });
  }

  function onMark() {
    errorText.set("");
    try {
      applyDraft(probe.markIntent());
    } catch (e) {
      errorText.set(String(e));
    }
  }

  function onCancelDraft() {
    errorText.set("");
    try {
      applyDraft(probe.cancelDraft());
    } catch (e) {
      errorText.set(String(e));
    }
  }

  function onContinue() {
    void run(async () => {
      const outcome = await probe.continueTrash();
      applyOutcome(outcome);
      draftReady.set(false);
      draftHeadline.set("Draft consumed");
      draftDetail.set("The review draft was consumed by the system trash request path.");
      const current = await probe.refreshAccess();
      applyAccess(current);
    });
  }

  function onRecover() {
    void run(async () => {
      applyOutcome(await probe.recoverPending());
      const current = await probe.refreshAccess();
      applyAccess(current);
    });
  }

  function onPickDocument() {
    void run(async () => {
      applySaf(await probe.pickDocumentViewOnly());
    });
  }

  void run(loadStartup);

  return (
    <View class="flex-1 bg-background pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)]">
      <Scroll class="flex-1 w-full max-w-[540px] self-center p-4">
        <View class="gap-3 pb-8">
          <Text class="text-xl font-semibold text-foreground">
            FileSwiper Android probe (debug only)
          </Text>
          <Text class="text-xs text-muted-foreground">{runtime()}</Text>
          <Text class="text-xs text-muted-foreground">
            Access: {accessStatus()} - {accessDetail()}
          </Text>

          <ProbeButton label="1. Grant image access (user tap)" onPress={onGrantAccess} />
          <ProbeButton label="2. Prepare probe fixture" onPress={onPrepareFixture} />
          <ProbeButton label="3. Mark intent (local only)" onPress={onMark} />
          <ProbeButton label="Refresh access status" onPress={() => { void run(async () => { applyAccess(await probe.refreshAccess()); }); }} />
          <ProbeButton label="Recover pending (no replay)" onPress={onRecover} />

          {thumbUrl().length > 0 ? (
            <Image src={thumbUrl()} class="w-32 h-32 rounded-xl" />
          ) : null}
          <Section title={mediaTitle()} body={mediaDetail()} />

          <View class="gap-1 rounded-xl bg-secondary p-3">
            <Text class="text-sm font-semibold text-foreground">Review: {draftHeadline()}</Text>
            <Text class="text-xs text-muted-foreground">{draftDetail()}</Text>
          </View>
          {draftReady() ? (
            <ProbeButton label="Continue: system trash request" onPress={onContinue} primary />
          ) : null}
          {draftReady() ? (
            <ProbeButton label="Cancel draft safely" onPress={onCancelDraft} />
          ) : null}

          <View class="gap-1 rounded-xl bg-secondary p-3">
            <Text class="text-sm font-semibold text-foreground">{outcomeTitle()}</Text>
            <Text class="text-xs text-foreground">{outcomeSummary()}</Text>
            <Text class="text-xs text-muted-foreground">{outcomeDetail()}</Text>
          </View>

          <ProbeButton label="Pick document (SAF view-only)" onPress={onPickDocument} />
          {safThumb().length > 0 ? (
            <Image src={safThumb()} class="w-32 h-32 rounded-xl" />
          ) : null}
          <Section title={safTitle()} body={safDetail()} />

          {errorText().length > 0 ? (
            <Text class="text-sm text-red-600">Error: {errorText()}</Text>
          ) : null}
          <Text class="text-xs text-muted-foreground">
            {busy() ? "Working..." : "Idle"}
          </Text>
        </View>
      </Scroll>
    </View>
  );
}

mount(App);
