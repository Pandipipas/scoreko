# Creating Overlay Skins for Scoreko

How Scoreko's OBS broadcast overlays work, and how to create, preview, and register a **Scoreboard** or **Commentary** skin.

---

## 1. How Scoreko Overlays Work

Scoreko serves live OBS Browser Sources on a **1920×1080 transparent canvas**:

- Scoreboard: `http://localhost:9090/graphics/scoreboard`
- Commentary: `http://localhost:9090/graphics/commentary`

Each overlay entrypoint (`src/graphics/scoreboard/main.vue` and `src/graphics/commentary/main.vue`) mounts `OverlayHost.vue`, which handles:

- Live reactive skin switching via `graphicsSettingsReplicant`
- Optional `?skin=<skin-id>` URL override for local development and testing
- Transparent, scrollbar-free `body` styling
- Error boundary fallback (`.overlay-error-banner`) so a broken skin does not fail silently during a tournament
- Lazy loading with automatic retries via `createSkinLoader()`

### Safe Zones & Dashboard Focus Preview

The **Graphics** tab in the dashboard previews overlays in two modes: **Full** (1920×1080) and **Focus** (cropped to the broadcast safe area defined in `src/shared/graphics.ts`):

| Overlay    | Full Canvas | Focus Crop (`x, y, width, height`) | Typical Placement  |
| :--------- | :---------- | :--------------------------------- | :----------------- |
| Scoreboard | `1920×1080` | `160, 0, 1600, 280`                | Top-center bar     |
| Commentary | `1920×1080` | `400, 790, 1120, 240`              | Bottom-center band |

Keeping your skin within the focus crop ensures it frames cleanly in both OBS and the dashboard's compact preview cards.

---

## 2. Project Layout for Skins

```text
src/
├── shared/
│   ├── overlay-skins.ts          # OverlaySkinMeta interface & SKIN_ID_PATTERN
│   ├── scoreboard-skins.ts       # Scoreboard skin registry (shown in Dashboard)
│   └── commentary-skins.ts       # Commentary skin registry (shown in Dashboard)
└── graphics/
    ├── OverlayHost.vue           # Dynamic skin host + ?skin= override + error boundary
    ├── shared/
    │   ├── index.ts              # Barrel export for all skin helpers & composables
    │   ├── skin-loader.ts        # createSkinLoader() async loader with retries
    │   ├── fit-text.ts           # fitText() & isSamplePreviewMode()
    │   ├── composables/
    │   │   ├── useScoreboardOverlay.ts
    │   │   ├── useCommentaryOverlay.ts
    │   │   ├── useFlagUrl.ts
    │   │   └── useFitText.ts
    │   └── fonts/                # Bundled offline fonts (.woff2 + .css)
    ├── scoreboard/
    │   ├── main.vue              # Async skin map for scoreboard skins & adaptations
    │   └── skins/
    │       ├── opeik-runback/    # Existing skin
    │       └── scoreko/
    │           ├── main.vue      # Standard Scoreko skin
    │           └── adaptations/
    │               └── tekken-8/ # Game-specific adaptation (uses scoreko-packs slug)
    │                   └── main.vue
    └── commentary/
        ├── main.vue              # Async skin map for commentary skins
        └── skins/
            ├── opeik-commentary/ # Existing skin
            └── scoreko/          # Scoreko commentary skin
```

---

## 3. Local Development & Preview Workflow

1. Install dependencies and start the Vite dev server:

   ```bash
   npm ci
   npm run dev
   ```

2. Open your skin directly in a browser with sample tournament data and a skin override, without OBS or the backend:

   - Scoreboard: `http://localhost:5173/graphics/scoreboard/main.html?preview=sample&skin=<your-skin-id>` (add `&sampleMode=2v2` or `&sampleMode=1v2` to preview duo layouts)
   - Commentary: `http://localhost:5173/graphics/commentary/main.html?preview=sample&skin=<your-skin-id>`

3. You can also test inside the full app (`npm run app:dev`) by opening the **Graphics** tab, selecting your skin from the dropdown, toggling **Sample Match Preview**, and checking all four preview backdrops (**Checker**, **Dark**, **Light**, **Chroma**) in both **Focus** and **Full** modes.

---

## 4. Step-by-Step: Creating a Scoreboard Skin

### Step 1 — Pick a Skin ID

Skin IDs must be unique, lowercase **kebab-case** matching `/^[a-z0-9]+(?:-[a-z0-9]+)*$/` (for example, `my-clean-bar` or `arcade-neo`).

### Step 2 — Create the Skin Folder & Component

Create `src/graphics/scoreboard/skins/<skin-id>/main.vue`. Put any skin-specific SVGs or images in `src/graphics/scoreboard/skins/<skin-id>/img/`.

Use `useScoreboardOverlay()` and `useFitText()` from `@/graphics/shared` instead of reading replicants or loading flags manually:

```vue
<script setup lang="ts">
import { ref } from 'vue';
import { useFitText, useScoreboardOverlay } from '@/graphics/shared';

const {
  scoreboard,
  leftName,
  rightName,
  leftTeam,
  rightTeam,
  leftFlagUrl,
  rightFlagUrl,
  leftScore,
  rightScore,
  leftBracketStatus,
  rightBracketStatus,
  leftScoreChange,
  rightScoreChange,
  roundText,
} = useScoreboardOverlay();

const leftNameWrapperRef = ref<HTMLElement | null>(null);
const leftNameTextRef = ref<HTMLElement | null>(null);
const rightNameWrapperRef = ref<HTMLElement | null>(null);
const rightNameTextRef = ref<HTMLElement | null>(null);

const { fit } = useFitText({
  leftName: {
    container: leftNameWrapperRef,
    text: leftNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [leftTeam, leftName, leftFlagUrl, leftBracketStatus],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [rightTeam, rightName, rightFlagUrl, rightBracketStatus],
  },
});
</script>
```

Check existing skins under `src/graphics/scoreboard/skins/` for complete reference implementations.

`useScoreboardOverlay()` also exposes game-format helpers for tag, assist, and duo games:

- `leftCharacter` / `rightCharacter` and `leftCharacters` / `rightCharacters` (full tag roster per side)
- `leftAssist` / `rightAssist` (exclusive assist slug, e.g. Mortal Kombat 1 Kameos)
- `leftDuoEnabled` / `rightDuoEnabled`, `leftPartnerName` / `rightPartnerName`, `leftPartnerTeam` / `rightPartnerTeam`, `leftPartnerCountry` / `rightPartnerCountry`, `leftPartnerFlagUrl` / `rightPartnerFlagUrl`, `leftHasSharedTeam` / `rightHasSharedTeam`, and structured `leftPlayers` / `rightPlayers` (`OverlaySidePlayer[]`) arrays for 2v2 / 1v2 games like 2XKO.

### Step 3 — Register the Async Loader

Add your skin to `src/graphics/scoreboard/main.vue`:

```ts
const skins: Record<string, Component> = {
  'opeik-runback': createSkinLoader(() => import('./skins/opeik-runback/main.vue')),
  'my-clean-bar': createSkinLoader(() => import('./skins/my-clean-bar/main.vue')),
};
```

### Step 4 — Register Dashboard Metadata

Add an entry to `src/shared/scoreboard-skins.ts` so the **Graphics** tab exposes your skin in the selector:

```ts
{
  id: 'my-clean-bar',
  name: 'My Clean Bar',
  author: 'your-github-handle',
  description: 'Short description of the skin style',
}
```

### Adding a Game-Specific Adaptation to an Existing Skin

If you are tailoring an existing skin to a specific game's HUD layout (for example, `scoreko` for _Tekken 8_), register it as an **adaptation** instead of a top-level theme so users pick the base theme first and then choose the game adaptation:

1. Create `src/graphics/<scoreboard|commentary>/skins/<skin-id>/adaptations/<game-slug>/main.vue`, where `<game-slug>` matches the game's pack ID in `scoreko-packs` (for example, `tekken-8`).
2. Register the async loader under `'<skin-id>-<game-slug>'` in `src/graphics/<scoreboard|commentary>/main.vue`:

   ```ts
   'scoreko-tekken-8': createSkinLoader(
     () => import('./skins/scoreko/adaptations/tekken-8/main.vue'),
   ),
   ```

3. Add an `OverlaySkinAdaptationMeta` entry to the parent skin's `adaptations` array in `src/shared/scoreboard-skins.ts` (or `src/shared/commentary-skins.ts`):

   ```ts
   adaptations: [
     {
       id: 'scoreko-tekken-8',
       slug: 'tekken-8',
       name: 'TEKKEN 8',
       author: 'Scoreko',
       description: 'Scoreko scoreboard tailored for Tekken 8 top HUD alignment',
     },
   ],
   ```

---

## 5. Step-by-Step: Creating a Commentary Skin

1. Create `src/graphics/commentary/skins/<skin-id>/main.vue` using `useCommentaryOverlay()` and `useFitText()`:

   ```ts
   const { leftCommentator, rightCommentator, leftCommentatorTwitter, rightCommentatorTwitter } =
     useCommentaryOverlay();
   ```

   `useCommentaryOverlay()` automatically:
   - Shows placeholder names (`COMMENTATOR 1` / `COMMENTATOR 2`) when both fields are empty
   - Hides the empty side when only one commentator is entered
   - Normalizes X/Twitter handles with a leading `@`
   - Switches to sample data when `?preview=sample` is active

2. Register the loader in `src/graphics/commentary/main.vue` using `createSkinLoader(...)`.
3. Register metadata in `src/shared/commentary-skins.ts`.

Check existing skins under `src/graphics/commentary/skins/` for complete reference implementations.

---

## 6. Available Data & Helpers Reference

### `useScoreboardOverlay(options?)`

| Property / Ref                               | Type                               | Notes                                                                    |
| :------------------------------------------- | :--------------------------------- | :----------------------------------------------------------------------- |
| `leftName` / `rightName`                     | `ComputedRef<string>`              | Override name, then player gamertag, then fallback                       |
| `leftTeam` / `rightTeam`                     | `ComputedRef<string>`              | Sponsor/team prefix (empty string when unset)                            |
| `leftCountry` / `rightCountry`               | `ComputedRef<string>`              | ISO country code or name override                                        |
| `leftFlagUrl` / `rightFlagUrl`               | `Ref<string>`                      | Lazy-loaded 4:3 SVG URL from `flag-icons` (cached)                       |
| `leftScore` / `rightScore`                   | `ComputedRef<number>`              | Current score (`0..99`)                                                  |
| `leftBracketStatus` / `rightBracketStatus`   | `ComputedRef<string>`              | Usually `'W'`, `'L'`, or `''`                                            |
| `leftScoreChange` / `rightScoreChange`       | `Ref<'up' \| 'down' \| ''>`        | Transient directional pulse when a score changes                         |
| `leftCharacter` / `rightCharacter`           | `ComputedRef<string>`              | Primary character slug (when using installed Game Packs)                 |
| `leftCharacters` / `rightCharacters`         | `ComputedRef<string[]>`            | All selected character slugs on each side (primary + tag slots)          |
| `leftAssist` / `rightAssist`                 | `ComputedRef<string>`              | Selected assist slug (e.g. Mortal Kombat 1 Kameo)                        |
| `leftDuoEnabled` / `rightDuoEnabled`         | `ComputedRef<boolean>`             | True when 2-player (Duo) mode is active on that side                     |
| `leftPartnerName` / `rightPartnerName`       | `ComputedRef<string>`              | Teammate override name or gamertag (empty when Duo is off or unset)      |
| `leftPartnerTeam` / `rightPartnerTeam`       | `ComputedRef<string>`              | Teammate sponsor/team prefix (empty when partner name is unset)          |
| `leftPartnerCountry` / `rightPartnerCountry` | `ComputedRef<string>`              | Teammate ISO country code or name override                               |
| `leftPartnerFlagUrl` / `rightPartnerFlagUrl` | `Ref<string>`                      | Lazy-loaded 4:3 SVG flag URL for the teammate                            |
| `leftHasSharedTeam` / `rightHasSharedTeam`   | `ComputedRef<boolean>`             | True when primary and partner share the same team prefix                 |
| `leftPlayers` / `rightPlayers`               | `ComputedRef<OverlaySidePlayer[]>` | Structured array of active players on each side (1 entry solo, 2 in duo) |
| `roundText`                                  | `ComputedRef<string>`              | Current round label (falls back to `'Round'`)                            |
| `game`                                       | `ComputedRef<string>`              | Active game name                                                         |
| `scoreboard` / `players` / `samplePreview`   | Reactive refs / boolean            | Raw replicant snapshots and preview-mode flag                            |

### `useCommentaryOverlay(options?)`

| Property / Ref                                       | Type                   | Notes                                            |
| :--------------------------------------------------- | :--------------------- | :----------------------------------------------- |
| `leftCommentator` / `rightCommentator`               | `ComputedRef<string>`  | Trimmed name, or `''` if only the other side set |
| `leftCommentatorTwitter` / `rightCommentatorTwitter` | `ComputedRef<string>`  | Normalized `@handle` (empty when unset)          |
| `hasAnyCommentator`                                  | `ComputedRef<boolean>` | True if at least one commentator name is present |
| `commentary` / `samplePreview`                       | Reactive ref / boolean | Raw replicant snapshot and preview-mode flag     |

### Bundled Offline Fonts

Never load fonts from external CDNs (tournaments often run offline or on restricted venue Wi-Fi). Import bundled fonts from `src/graphics/shared/fonts/`:

- `bebas.css` → `'Bebas Neue Regular'`, `'Bebas Neue Bold'`
- `gilroy.css` → `'Gilroy'` (weight `800`, great for tabular scores)
- `rounded-mplus.css` → `'Rounded Mplus Regular'`, `'Rounded Mplus Bold'` (includes Japanese/CJK glyph coverage)

If your skin requires a new font, bundle its `.woff2` file under `src/graphics/shared/fonts/` (or inside your skin folder if skin-specific) and verify its license is compatible with GPL-3.0.

---

## 7. Broadcast-Safe Styling Checklist

- **Keep the canvas transparent:** Never set an opaque background on `html`, `body`, or a full-screen wrapper.
- **No scrollbars or pointer interception:** Set `pointer-events: none` on the root overlay container and keep all elements inside `1920×1080`.
- **Scope your CSS variables:** Define custom properties on your skin's root class (e.g., `.my-skin-root { --accent: ... }`) inside `<style scoped>`. Do not put skin-specific variables on `:global(:root)`.
- **Handle real tournament edge cases:**
  - Very long sponsor + gamertag strings (use `useFitText()` plus `white-space: nowrap; overflow: hidden; text-overflow: ellipsis;`)
  - Non-Latin / CJK gamertags (include `'Rounded Mplus Bold'` as a fallback font)
  - Missing country flags, empty sponsor tags, empty bracket status (`W`/`L`), empty round labels
  - Single commentator vs. two commentators, and commentators without Twitter/X handles
  - Two-digit scores (`10`+): use `font-variant-numeric: tabular-nums`

---

## 8. Pre-PR Verification

Before opening a pull request targeting `dev`:

```bash
npm run check
npm run build
```

Include a screenshot of your skin in the PR description (testing both **Checker** and **Dark/Light** backdrops in the **Graphics** tab makes review much faster).
