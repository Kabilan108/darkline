# Design

Exceptions are allowed only with the owner's explicit approval; each one is noted at the code where it applies.

How Darkline moves, looks and reads. One rule a line; the note after it says where it comes from.

## General

### Motion

- Things appear complete on the next frame: windows, dialogs, popovers, menus, tooltips, rows, pills and pages never fade, scale or slide in. *(owner; abattoir Motion)*
- Leaving may fade: a menu or popover fades and shrinks to .96 toward its trigger in about .2–.25 s, a dialog in about .15 s. *(abattoir Motion)*
- What a shortcut opens also closes at once. *(abattoir Motion)*
- What's there at launch starts at rest, and the first second stays still: slow work starts after the first frame. *(abattoir Motion; Rune)*
- Direct input lands 1:1 on the next frame: scrolling, pinching, dragging, typing. *(abattoir Motion)*
- A notched mouse wheel's step glides, as browsers' do: a quarter of the way on its own frame, the rest in .24 s with no overshoot; under Reduce Motion it lands at once. Approved exception. *(owner, #491)*
- What people do all day has no motion: turning pages, go to page, switching tabs, picking thumbnails, find next. *(abattoir Motion)*
- Only something that stays on screen and changes place may move (pages re-laid out, a dragged tab or thumbnail, a selection highlight); no crossfades, blur or bounce. *(abattoir Motion; Kit)*
- Zooming and changing pages per row (1, 2, 4, 8 or 16) move the pages to their new places, those coming into or leaving the view included, so people see where pages go. Approved exception. *(owner)*
- Springs have no bounce, take .2–.45 s, retarget mid-flight, exit about a fifth faster, and come from named tokens, never raw numbers. *(abattoir Motion)*
- Animate transform and opacity only, never layout. *(abattoir Motion; opencode.ai)*
- Under Reduce Motion: no travel or scale; a close is a short fade (.15–.2 s) or nothing; loops stop. *(abattoir Motion)*
- Progress moves linearly and stops when done or off screen; nothing pulses that isn't loading. *(abattoir Motion)*
- A pill or toast that leaves on its own shows the time left as a thin line along its foot, draining linearly; hover pauses it. *(owner)*

### Speed and stability

- Nothing moves as it loads: a page's box comes from its size before its pixels, and text never escapes its box. *(abattoir UI; Kit)*
- Keep the current view up to 150 ms while the next gets ready; only then show progress, never a flash of placeholders. *(abattoir UI)*
- Act on the press; if it fails, undo it and say so until dismissed. *(abattoir UI)*

### Controls

- Numbers that change (page, zoom, sizes) use tabular figures. *(abattoir UI)*
- Cut file names and paths in the middle; fade content at a scroll edge rather than cutting it hard. *(abattoir UI)*
- No greyed-out buttons: show the step that unblocks the action; a running action keeps its button's width, with a spinner. *(abattoir UI)*
- A switch applies at once; a choice that waits for Apply is a checkbox. *(abattoir UI)*
- Destructive items go last in a menu, after a separator, in the danger colour. *(abattoir UI)*
- One theme colour, the brand's Verdigris by default or one from msg-bot's palette, fills the primary buttons and the checked switches and checkboxes, white on it; its accent marks meaning (the selection, focus, the current page, the active tool, progress). Black and white, the neutral choice, keeps the text colour, and its accent is neutral too: ink in light, a graphite in dark that holds on white paper. *(owner; msg-bot)*

### Bars and pills

- A floating bar or pill is one capsule, its radius half its height; one that grows changes its size, never its corners. *(hex design system; opencode-ios composer; opencode-android: a radius at most half the height)*
- Its items sit one inset in from its edge all round (4), all one height; every shape inside is concentric, its radius the pill's less the inset, so a full-height item is a capsule too. *(hex design system: `R_inner = R_outer − inset`)*
- Its items share its width equally (a word that doesn't fit its cell drops every item's word, never one), or keep one gap between them when they're as wide as their words. *(Material navigation bar)*
- A selected item's highlight is its own cell's concentric capsule, the item's full height, never a smaller mark with a radius of its own. *(opencode-ios: `ConcentricRectangle` inside the glass)*
- A trailing action (Done) is an item like the rest: the same height and inset, a concentric capsule, in the primary style (the theme colour, white on it). *(opencode-ios composer's send button; owner)*

### Words

- Sentence case on buttons, menus and titles, starting with a verb; "Cancel", "Done" and "Close" are the exceptions. *(owner; abattoir UI)*
- Real punctuation: "…" only when input follows, curly quotes, "–" in ranges, "×" in sizes. *(abattoir UI)*
- A confirmation asks the real question with the thing's name; its button repeats the verb and the thing; no × beside Cancel. *(abattoir UI)*
- An empty view says what goes there and offers the one action that fills it. *(abattoir UI)*

### Errors

- Where an error shows follows what it's about; it says what happened and what to do, in sentence case ("Couldn't <verb> <noun>"), never "Error" or a code (codes go under Details). *(owner; abattoir UI; opencode-ios)*
- A field or an object (a password, a name, words in a text box or a paragraph, a stamp's words): inline under it, its outline and the words in the danger colour after the warning circle; the editor stays open with what was typed, checked as it's typed, until it's fixed or closed. *(owner)*
- A document that can't be shown: in its place, what happened, what to do and one button. *(owner)*
- An action that failed (save, print, export, share, replace, a page operation): an error pill where the status pills sit (above the dock on the phones), 16 from the sides, on the base surface, never filled red: the warning circle in the danger colour, the words, the fix as its button, and Close, with no countdown line. It goes only when it's closed, the fix works or what it's about goes. *(owner)*
- A choice only the person can make (unsaved changes that couldn't be saved on leaving): a dialog, the question as its title, verbs on its buttons. *(owner)*
- A notice about the document that isn't an error (repaired, recovered) is neutral, under the top bar on all three apps. *(owner)*
- A confirmation is a neutral hint pill that leaves with its countdown line; an error never shows only in a timed toast or hint, or only in the log. *(owner; abattoir UI)*

## Desktop

- Hover lands the frame the pointer arrives; it may ease out over about 100 ms. *(abattoir Motion; Kit)*
- A change that resizes the pages (the sidebar, a row over the pages) lands at once: animating it would lay the pages out on every frame. *(Darkline)*
- Overlay scroll bars follow the system, fading in and out as its own do. Approved exception. *(owner)*
- Icon-only buttons have a tooltip naming the action, and the same accessible label. *(abattoir UI)*
- Focus rings only for the keyboard; a selection turns grey when its window isn't active. *(abattoir UI)*
- Every command works from the keyboard, its shortcut kept in the one table that also draws the shortcut list. *(abattoir UI)*
- Read ahead on hover and keyboard highlight, in a queue that never delays a click. *(abattoir UI)*

## Mobile

- Every control has a 44 pt target (48 dp on Android), however small its icon, and an accessible label. *(abattoir UI; Material)*
- Navigation uses the platform's own transition. *(abattoir Motion)*
- Search steps and acts at the bottom on phones, within thumb reach, in each platform's style: the field under the top bar, the count, steps, replace and its result above the keyboard. *(owner)*
- A sheet follows a drag 1:1 and, on release, dismisses on a flick or past its threshold. *(abattoir Motion)*

---
Sources: Anomaly's abattoir guides (Motion, UI); Kit's design notes; Rune's agent rules; the opencode.ai site's design rules; hex's design system (its concentric radii); the OpenCode apps (opencode-ios, opencode-android); Material's navigation bar.
