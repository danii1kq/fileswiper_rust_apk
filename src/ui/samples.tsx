import { Image, type ImageAsset } from "nsh";

import audioFavoriteSong from "./samples/audio-favorite-song.svg";
import audioQuietEvening from "./samples/audio-quiet-evening.svg";
import audioSummerRain from "./samples/audio-summer-rain.svg";
import audioVoiceNote from "./samples/audio-voice-note.svg";
import docRentalAgreement from "./samples/doc-rental-agreement.svg";
import docResume from "./samples/doc-resume.svg";
import docShoppingList from "./samples/doc-shopping-list.svg";
import photoDuskLake from "./samples/photo-dusk-lake.svg";
import photoGardenFlowers from "./samples/photo-garden-flowers.svg";
import photoLakeSunset from "./samples/photo-lake-sunset.svg";
import photoMorningFog from "./samples/photo-morning-fog.svg";
import photoOldBridge from "./samples/photo-old-bridge.svg";
import photoParkWalk from "./samples/photo-park-walk.svg";
import photoWindowPortrait from "./samples/photo-window-portrait.svg";
import photoWinterForest from "./samples/photo-winter-forest.svg";
import videoCatPlay from "./samples/video-cat-play.svg";
import videoFireworks from "./samples/video-fireworks.svg";
import videoFirstSnow from "./samples/video-first-snow.svg";
import videoMountainTrip from "./samples/video-mountain-trip.svg";
import videoSeaSurf from "./samples/video-sea-surf.svg";

type SampleSet = {
  first: number;
  assets: readonly ImageAsset[];
};

const photo: SampleSet = {
  first: 0,
  assets: [
    photoLakeSunset,
    photoWindowPortrait,
    photoParkWalk,
    photoGardenFlowers,
    photoMorningFog,
    photoOldBridge,
    photoDuskLake,
    photoWinterForest,
  ],
};

const video: SampleSet = {
  first: 8,
  assets: [videoFirstSnow, videoSeaSurf, videoFireworks, videoMountainTrip, videoCatPlay],
};

const audio: SampleSet = {
  first: 13,
  assets: [audioQuietEvening, audioSummerRain, audioFavoriteSong, audioVoiceNote],
};

const document: SampleSet = {
  first: 17,
  assets: [docRentalAgreement, docShoppingList, docResume],
};

function setFor(family: string): SampleSet {
  switch (family) {
    case "video":
      return video;
    case "audio":
      return audio;
    case "document":
      return document;
    default:
      return photo;
  }
}

function artwork(family: string, index: number): ImageAsset {
  const set = setFor(family);
  const position = Number.isFinite(index) ? Math.trunc(index) : 0;
  const count = set.assets.length;
  const slot =
    position >= set.first && position < set.first + count
      ? position - set.first
      : ((position % count) + count) % count;
  return set.assets[slot];
}

/**
 * Decorative offline practice preview for a `tiny()` fixture.
 * `index` is the 0-based fixture index; `family` is "photo", "video", "audio" or "document".
 * Fills its parent uncropped (`objectFit: "contain"`) and exposes no text or actions.
 */
export function Sample(props: { index: number; family: string }) {
  return (
    <Image
      src={artwork(props.family, props.index)}
      class="flex-1 w-full"
      style={{ objectFit: "contain" }}
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
    />
  );
}
