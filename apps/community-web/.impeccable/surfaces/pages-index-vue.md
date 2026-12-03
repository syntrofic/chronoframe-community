---
version: 1
slug: "pages-index-vue"
primary_target: "pages/index.vue"
related_targets: []
---

# Surface brief: community landing page

## Scope and mode

Route `/`, Persuade. The visitor is a普通摄影用户 deciding whether this service is worth trusting with their photos.

## Audience, job, action, proof, constraints

The visitor should understand that ChronoFrame 公益相册 lets them upload photos, organize a gallery wall and albums, choose what becomes public, and share a public gallery after review. The action is the single unified「登录或注册」entry, or the existing session continuation action. Proof must be concrete: a gallery-window product demonstration, review/privacy boundaries, album/photo-wall capabilities, and the free public-service identity. Do not fabricate users, testimonials, metrics, or endorsements. Preserve Casdoor unified login, dev-session access, login failure states, initialized-user continuation, AGPL source link, and responsive accessibility.

## Direction contract

THESIS: The landing page is a single non-scrolling product doorway: the left side gives the unified sign-in action and concise trust boundaries, while the right side proves the product with an actual public-gallery screenshot.

OWN-WORLD: Astryx Neutral restraint: white page, grayscale typography and borders, minimal black action, thin neutral rules, and a real rendered gallery screenshot. Color comes from the public landscape photography inside the product interface, not from the page background.

STORY: The visitor immediately understands “I can publish a gallery like this”, sees the concise review/privacy/free-service facts beside one sign-in action, and does not need to scroll.

FIRST VIEWPORT: The whole page is the first and only viewport. Desktop uses a two-column composition: left copy and action, right a large browser-framed real interface screenshot populated only with CC0 public landscape photography. Mobile stacks compact copy first, then the screenshot. The primary action sits inside the viewport in both cases and the page does not scroll.

FORM: Chosen form 1, the gallery-window concept selected by the user; seed: none (pinned) “画廊橱窗”.

FINISH: reviewed locally at desktop 1440×900 and mobile 390×844; single-viewport contract passed; manual detector passed with zero findings; verdict: PASS with scoped caveat that the independent fresh-eyes review was performed in-thread because subagent use was not authorized in this session. DESIGN.md and asset provenance are documented.

## Update: Vue 3 + Astryx login-split

The page was rebuilt on the Astryx `login-split` template with `@syntrofic/core` (Vue 3 port) and the Neutral theme. The browser-framed screenshot was replaced by a gapless CC0 photo-wall cover that fills its cell with `object-fit: cover` at every viewport. The one-non-scrolling-viewport and gallery-window directions above no longer apply; the page is a centered split card that scrolls inside the Astryx `AppShell` when the viewport is short.
