//! The stylesheet. Written for Blitz: block and flex layout only, no inline
//! padding/margin, no ruby, real font faces (no synthetic bold).

pub const CSS: &str = r#"
html, body, #main { margin: 0; padding: 0; height: 100%; }
body {
  background: #fbf8f1; color: #2b2620;
  font-family: "Gentium", serif, "Ezra SIL"; font-size: 17px;
}
.app { display: flex; flex-direction: column; height: 100vh; }

.bar {
  display: flex; flex-wrap: wrap; align-items: center; gap: 8px;
  padding: 8px 12px; background: #efe6d2; border-bottom: 1px solid #d9ccae;
  font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px;
}
.group { display: flex; align-items: center; gap: 6px; }
.title { font-family: "Gentium", serif, "Ezra SIL"; font-size: 20px; min-width: 9em; text-align: center; }
button {
  font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; color: #2b2620;
  background: #fbf8f1; border: 1px solid #cbbd9c; border-radius: 6px; padding: 4px 10px;
}
button { flex-shrink: 0; white-space: nowrap; }
button.nav { font-size: 20px; padding: 0 12px; }
.field {
  font-size: 14px; padding: 5px 8px; border: 1px solid #cbbd9c; border-radius: 6px;
  background: #fffdf8; color: #2b2620; width: 14em;
}
/* a phone held upright with two or more Bibles: a pane per Bible, one above
   the other, each scrolling (the reading area itself doesn't) */
.main.split { overflow-y: hidden; padding-left: 0; padding-right: 0; display: flex; flex-direction: column; }
.split { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; }
.split-pane { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; }
.split-pane + .split-pane { border-top: 2px solid #cbbd9c; }
.pane-label { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #8a7f6a; padding: 3px 14px 0 14px; text-align: right; }
.pane-scroll { flex: 1 1 0; min-height: 0; overflow-y: scroll; padding: 0 14px 12px 14px; }
/* the chooser's "Go to" box fills its row */
.goto-row { flex-wrap: nowrap; padding-bottom: 6px; }
.goto-row .field { flex-grow: 1; width: auto; min-width: 0; max-width: 30em; font-size: 16px; }
.toggles { display: flex; gap: 6px; flex-wrap: wrap; }
.toggle { color: #8a7f6a; }
.toggle.on { background: #4b6b3a; color: #fbf8f1; border-color: #4b6b3a; }

.message {
  padding: 6px 14px; background: #fff3cd; color: #6b4e00; border-bottom: 1px solid #e8d48a;
  font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px;
}

.body { display: flex; flex: 1; min-height: 0; }
.fs-exit { position: absolute; top: 6px; right: 10px; z-index: 20; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; padding: 4px 10px; color: #8a7f6a; background: #fbf8f1; border: 1px solid #d9ccae; border-radius: 12px; opacity: 0.85; }
.reading-area { flex: 1 1 0; min-width: 0; min-height: 0; display: flex; flex-direction: column; }
.reading-area.two { flex-grow: 2; }
.reading-row { flex: 1 1 0; min-width: 0; min-height: 0; display: flex; }
.main { flex: 1; overflow-y: scroll; padding: 0 12px 40px 12px; min-width: 0; }
/* the header: ☰, ‹ reference ›, search; then the tabs of open books */
.hbar { display: flex; align-items: center; justify-content: space-between; padding: 2px 4px; background: #efe6d2; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.hicon { border: none; background: transparent; padding: 9px 11px; }
.hicon.on { background: #f1eadb; }
.hcenter { display: flex; align-items: center; gap: 2px; min-width: 0; }
.hnav { border: none; background: transparent; font-size: 26px; color: #4b6b3a; padding: 0 12px 4px 12px; }
.htitle { border: none; background: transparent; display: flex; flex-direction: column; align-items: center; padding: 2px 6px; min-width: 7em; }
.hreference { font-family: "Gentium", serif, "Ezra SIL"; font-size: 20px; color: #2b2620; }
.hsub { font-size: 11px; color: #8a7f6a; letter-spacing: 1px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 16em; }
.field-hint { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; padding: 12px 2px 0 2px; }
.ic-menu { display: flex; flex-direction: column; justify-content: space-between; width: 22px; height: 17px; }
.ic-bar { height: 2.5px; border-radius: 2px; background: #6d6455; }
.ic-search { position: relative; width: 22px; height: 22px; }
.ic-lens { position: absolute; left: 1px; top: 1px; width: 13px; height: 13px; border: 2.5px solid #6d6455; border-radius: 50%; }
.ic-handle { position: absolute; left: 14px; top: 15px; width: 8px; height: 2.5px; border-radius: 2px; background: #6d6455; transform: rotate(45deg); }
.tabrow { position: relative; display: flex; flex-wrap: wrap; gap: 6px; padding: 4px 10px 6px 10px; background: #efe6d2; border-bottom: 1px solid #d9ccae; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.tabrow.raised { z-index: 30; }
/* the main tabs and a work pane's, side by side, are one height (D35) */
.tabrow { box-sizing: border-box; min-height: 41px; }
.tab { font-size: 14px; padding: 4px 12px; border: 1px solid #d9ccae; border-radius: 14px; background: #fbf8f1; color: #6d6455; }
.tab.on { background: #4b6b3a; border-color: #4b6b3a; color: #fbf8f1; }
.tab.on.active { border-color: #2b2620; }
.tab.plus { font-size: 16px; padding: 3px 13px; color: #4b6b3a; border-style: dashed; }
.shade { position: absolute; left: 0; right: 0; top: 0; bottom: 0; background: rgba(43, 38, 32, 0.35); z-index: 20; }
.drawer { position: absolute; left: 0; top: 0; bottom: 0; width: 17em; display: flex; flex-direction: column; background: #fbf8f1; z-index: 21; padding: 18px 0; font-family: sans-serif, "Ezra SIL", "Gentium"; border-right: 1px solid #d9ccae; overflow-y: auto; }
.drawer-head { font-family: "Gentium", serif; font-size: 22px; color: #4b6b3a; padding: 30px 22px 14px 22px; }
.drawer-item { font-size: 16px; padding: 13px 22px; color: #2b2620; border: none; border-bottom: 1px solid #efe7d6; border-radius: 0; background: transparent; text-align: left; }
.drawer-item.on { background: #f1eadb; color: #4b6b3a; }
.drawer-note { font-size: 12px; color: #8a7f6a; padding: 0 22px 10px 22px; }
.popover { position: absolute; left: 10px; top: 100%; z-index: 31; display: flex; flex-direction: column; background: #fbf8f1; border: 1px solid #d9ccae; border-radius: 10px; min-width: 16em; max-width: 24em; }
.pop-title { font-size: 13px; color: #8a7f6a; padding: 10px 16px 6px 16px; border-bottom: 1px solid #efe7d6; }
.pop-item { font-size: 15px; padding: 11px 16px; color: #2b2620; display: flex; justify-content: space-between; gap: 18px; border: none; border-radius: 0; background: transparent; text-align: left; }
.pop-item.pop-close { color: #a0301e; }
.pop-hint { font-size: 12px; color: #8a7f6a; }
.sheet { position: absolute; left: 0; right: 0; bottom: 0; z-index: 21; max-height: 75%; overflow-y: auto; display: flex; flex-direction: column; background: #fbf8f1; border-top: 1px solid #d9ccae; border-radius: 14px 14px 0 0; font-family: sans-serif, "Ezra SIL", "Gentium"; padding: 8px 0 30px 0; }
.chips { display: flex; flex-wrap: wrap; gap: 6px; padding: 10px 16px 4px 16px; }
.chip { font-size: 13px; padding: 4px 12px; border-radius: 14px; }
.chip.on { background: #4b6b3a; border-color: #4b6b3a; color: #fbf8f1; }
#kind-chips { padding: 4px 0 10px 0; }
.found { background: #fbeaa0; }
.row.lnk .vnum, .row.lnk .vn-cell, .seg.lnk .vn-inline { color: #4b6b3a; font-weight: bold; }
.row.bmk .vnum, .row.bmk .vn-cell, .seg.bmk .vn-inline { color: #b04a2a; font-weight: bold; }
.note-links { margin-top: 10px; }
.passage { margin-right: 10px; }
.passage .unlink { border: none; background: transparent; padding: 0 4px; color: #8a7f6a; }
.passage-add { margin-top: 8px; }
.res-item.about-item { display: block; width: 100%; padding: 10px 0; border-bottom: 1px solid #efe7d6; }
.cmp-item { padding: 8px 0; border-bottom: 1px solid #efe7d6; }
.cmp-name { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #4b6b3a; font-weight: bold; }
.cmp-text { margin-top: 2px; }
.link-item { display: block; width: 100%; text-align: left; border: none; border-bottom: 1px solid #efe7d6; border-radius: 0; background: transparent; padding: 10px 0; font-size: 15px; }
.link-item.on { color: #4b6b3a; }
.passage-add { align-items: center; }
#passage-input { flex: 1; min-width: 100px; }
#link-filter { flex: 1; min-width: 100px; }
.note-body { min-height: 320px; }
.field.wide.note-title-field { display: block; width: 100%; box-sizing: border-box; margin: 14px 0 10px 0; font-size: 20px; }
.note-heading { text-align: left; }
.note-nb { margin-top: 18px; }
.res-item.nb-item { display: block; width: 100%; text-align: left; padding: 12px 0; border-bottom: 1px solid #efe7d6; }
#notes-search { margin: 12px 0 4px 0; }
.nb-title { margin: 10px 0 6px 0; }
.found-here .found { background: #f2cd5c; }
.cited-here { background: #fbefc9; border-radius: 4px; }
.hit button.link { white-space: normal; text-align: left; }
.sheet-group { font-size: 12px; color: #4b6b3a; letter-spacing: 1px; padding: 14px 20px 4px 20px; }
.sheet-item { font-size: 15px; padding: 9px 20px; color: #2b2620; border: none; border-radius: 0; background: transparent; text-align: left; }
.sheet-empty { font-size: 14px; color: #8a7f6a; padding: 14px 20px 4px 20px; }
.sheet-more { font-size: 15px; padding: 14px 20px 4px 20px; color: #3f6a8a; border: none; background: transparent; text-align: left; }
.searchpage { display: flex; flex-direction: column; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.searchbar { display: flex; padding: 10px 0 8px 0; }
.searchfield { flex: 1; font-size: 17px; padding: 8px 12px; border: 1px solid #d9ccae; border-radius: 8px; background: #fffdf8; }
.goto { font-size: 17px; padding: 14px 16px; color: #2b2620; border: none; border-bottom: 1px solid #efe7d6; border-radius: 0; background: #f1eadb; text-align: left; }
/* a commentary or dictionary tab, in place of the Bibles */
.booktab { max-width: 40em; margin-left: auto; margin-right: auto; padding-bottom: 30px; }
.book-sec { padding-bottom: 14px; }
.book-head { font-family: sans-serif, "Ezra SIL", "Gentium"; font-weight: bold; font-size: 14px; color: #4b6b3a; padding: 14px 0 6px 0; }
.book-head.dict-head { font-family: "Gentium", serif, "Ezra SIL"; font-size: 24px; color: #2b2620; }
.tab.book { border-style: solid; font-style: italic; }
/* the study assistant: its question, answer (sentences the checks doubt are
   marked: no source, a bad citation, little in common with the source) and sources */
.ask { font-family: sans-serif, "Ezra SIL", "Gentium"; }
.ask-row { display: flex; align-items: center; gap: 8px; padding-top: 6px; }
.ask-passage { flex: 0 1 14em; font-size: 15px; padding: 6px 10px; }
.ask-q { font-weight: bold; padding: 10px 0 4px 0; }
.ask-text { font-family: "Gentium", serif, "Ezra SIL"; font-size: 17px; line-height: 1.55; }
.ask-s.uncited { color: #8a7f6a; text-decoration: underline dotted; }
.ask-s.weak { background: #fbefc9; }
.ask-s.bad { background: #f6dcd5; color: #7a2412; }
.ask-src-text { font-family: "Gentium", serif, "Ezra SIL"; font-size: 15px; padding: 4px 20px 12px 20px; color: #2b2620; }
.ask .sheet-item { display: block; width: 100%; white-space: normal; padding-left: 0; padding-right: 0; }
.ask .sheet-group { padding-left: 0; }
.ask-src-text { padding-left: 0; padding-right: 0; }
.ask-cite { display: inline-block; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; font-weight: bold; color: #3f6a8a; background: inherit; border: none; border-radius: 0; padding: 0; }
.ask-cited { background: #f1eadb; border-left: 3px solid #3f6a8a; padding: 8px 12px; margin: 8px 0; }
.ask-cited-head { font-size: 14px; }
.serve-group { margin-top: 16px; }
.ask-turn { border-bottom: 1px solid #e3d8bf; padding-bottom: 4px; margin-bottom: 4px; }
.ask-follow-row { padding-top: 12px; }
.ask-follow-row .searchfield { flex: 1; }
.ask-cited .ask-src-text { padding: 4px 0 8px 0; }
.server-form { display: flex; flex-direction: column; gap: 4px; margin: 6px 0 10px 0; }
.server-form label { margin-top: 6px; }
.ask-group { padding-left: 0; padding-right: 0; }
.server-models { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; margin-top: 8px; }
.model-row { display: flex; justify-content: space-between; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid #efe7d6; }
/* a book tab: its contents, and a section's text */
.toc-title { font-family: "Gentium", serif, "Ezra SIL"; font-size: 22px; color: #2b2620; text-align: center; padding: 18px 12px 2px 12px; }
.toc-author { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; color: #8a7f6a; text-align: center; padding-bottom: 14px; }
.toc-item { display: block; width: 100%; box-sizing: border-box; white-space: normal; font-size: 16px; padding: 11px 12px; color: #2b2620; border: none; border-bottom: 1px solid #efe7d6; border-radius: 0; background: transparent; text-align: left; }
.toc-item.on { color: #4b6b3a; font-weight: bold; }
.bk-head { font-family: sans-serif, "Ezra SIL", "Gentium"; font-weight: bold; font-size: 1.05em; color: #4b6b3a; text-align: center; padding: 22px 0 12px 0; }
.bk-par { padding-top: 10px; }
.bk-par.cont { padding-top: 0; }
.bk-verse { padding-left: 28px; padding-top: 10px; }
.bk-verse.cont { padding-top: 0; }
.bk-verse.ind { padding-left: 56px; }
.bk-par.ind { padding-left: 28px; }
.bk-quote { padding: 10px 0 0 28px; font-size: 0.95em; }
.bk-q { padding-top: 16px; font-weight: bold; }
.bk-a { padding-top: 6px; }
.bk-a.cont { padding-top: 0; }
.bk-q.cont { padding-top: 0; }
.bk-proof { padding: 6px 0 0 18px; font-size: 0.88em; }
.bk-mark { display: inline-block; min-width: 12px; text-align: center; color: #4b6b3a; font-weight: bold; }
.bk-mark.on { color: #3f6a8a; }
.bk-note { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; color: #2b2620; background: #f1eadb; border-left: 3px solid #4b6b3a; padding: 8px 12px; margin-top: 8px; }
.bk-note-n { color: #4b6b3a; font-weight: bold; }
.bk-next { display: block; font-size: 15px; padding: 12px 18px; margin: 26px auto 10px auto; color: #3f6a8a; border: 1px solid #efe7d6; border-radius: 8px; background: transparent; }
.pop-item.off { color: #8a7f6a; }
.crash-log { font-family: monospace; font-size: 11px; white-space: pre-wrap; background: #f1eadb; padding: 8px; max-height: 20em; overflow-y: auto; color: #2b2620; }
.goto-note { font-size: 14px; color: #a0301e; padding: 10px 16px; }
.goto.search-for { background: transparent; color: #4b6b3a; }
.res-group { font-size: 12px; color: #4b6b3a; letter-spacing: 1px; padding: 16px 16px 4px 16px; }
.res-item { font-size: 15px; padding: 8px 16px; color: #2b2620; border: none; border-radius: 0; background: transparent; text-align: left; }
/* the diagnostics line (Settings), over everything at the bottom */
.app { position: relative; }
.diag { position: absolute; left: 0; right: 0; bottom: 0; z-index: 10; padding: 4px 8px 28px 8px; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #fbf8f1; background: #2f5674; pointer-events: none; }
/* reading and lists scroll up and down only: a drag that drifts sideways
   moves nothing sideways (swipes between chapters still work) */
.main, .pane-scroll, .panel { touch-action: pan-y; }
.panel.tall { width: 30em; }
/* dragged to size what is beside or under the reading */
.divider { flex: 0 0 auto; width: 9px; display: flex; align-items: center; justify-content: center; cursor: col-resize; touch-action: none; background: #f6f0e2; border-left: 1px solid #d9ccae; }
.divider .grip { width: 3px; height: 40px; border-radius: 2px; background: #cbbd9c; }
.divider.dragging .grip { background: #4b6b3a; }
.divider + .panel, .divider + .side { border-left: none; }
/* work panes (D35): their own tabs, and the one shown */
.work { flex: 1 1 0; min-width: 0; min-height: 0; display: flex; flex-direction: column; border-left: 1px solid #d9ccae; }
.divider + .work { border-left: none; }
.work-tabs { padding: 4px 8px 6px 8px; align-items: center; }
.work-close { margin-left: auto; }
.col-head { box-sizing: border-box; min-height: 32px; padding-top: 0; padding-bottom: 0; }
/* a work pane's header over its tabs (also under the reading, on a phone held upright): tight */
.work-head { display: flex; align-items: center; justify-content: space-between; padding-left: 4px; padding-right: 4px; background: #efe6d2; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.col-head .hicon { padding: 4px 9px; }
.col-head .hnav { font-size: 22px; line-height: 1; padding: 0 10px 2px 10px; }
.col-head .htitle { padding: 1px 6px; min-width: 0; }
.col-head .hreference { font-size: 17px; line-height: 1.2; }
.col-head .close { padding: 0 7px; line-height: 1.3; }
.work-head .head-side { flex: 0 0 72px; display: flex; justify-content: flex-end; align-items: center; gap: 4px; }
.work-head .work-close { margin-left: 0; }
.work-head .work-nav { flex: 1 1 auto; min-width: 0; justify-content: center; }
.work-head .work-nav .hnav { flex-shrink: 0; }
.work-head .work-nav .htitle { flex: 0 1 auto; min-width: 0; overflow: hidden; }
.work-head .work-nav .hreference { display: block; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
/* tabs under those headers: tight too, and one height side by side */
.body.cols .tabrow, .work-tabs { padding: 2px 8px 3px 8px; min-height: 34px; }
.body.cols .tab, .work-tabs .tab { padding: 3px 11px; }
.body.cols .tab.plus { padding: 2px 12px; line-height: 1.2; }
.htitle.follows .hreference { color: #8a7f6a; }
.work .reading.single, .body.with-work .reading.single { width: auto; min-width: 0; max-width: 40em; }
/* a book or note beside the Bibles (wide windows) */
.side { width: 46%; min-width: 20em; max-width: 46em; flex-shrink: 0; display: flex; flex-direction: column; border-left: 1px solid #d9ccae; }
.side-head { display: flex; align-items: center; gap: 4px; padding: 4px 8px; background: #f6f0e2; border-bottom: 1px solid #d9ccae; }
.side-head .htitle { flex: 1; min-width: 0; }
.side-scroll { flex: 1; min-height: 0; overflow-y: scroll; padding: 0 14px 40px 14px; touch-action: pan-y; }
.panel {
  width: 22em; flex-shrink: 0; overflow-y: scroll; padding: 10px 14px;
  background: #f6f0e2; border-left: 1px solid #d9ccae; font-size: 15px;
}

.pane-top { height: 0; }
/* one Bible in a wide window: as wide as one column of two side by side
   (half the pane, at least 34em), centred; side by side Bibles and the
   interlinear use the whole width */
.reading.single { width: 50%; min-width: 34em; margin-left: auto; margin-right: auto; }
/* with a book, note or panel beside it the pane is narrower: the column
   takes what there is (up to 40em), never wider than the pane */
.body.beside .reading.single, .body.with-panel .reading.single { width: auto; min-width: 0; max-width: 40em; }
.colheads { display: flex; padding-top: 8px; border-bottom: 1px solid #e3d8bf; }
.colhead { flex-grow: 1; flex-shrink: 1; flex-basis: 0; min-width: 14em; padding: 0 10px 4px 10px; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; letter-spacing: 1px; }
.colhead.rtl { text-align: right; }

.row { display: flex; padding: 6px 0; border-bottom: 1px solid #efe7d6; }
.row.target { background: #fbefc9; }
.vnum { width: 2.2em; flex-shrink: 0; text-align: right; padding-right: 8px; color: #a08f6c; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; padding-top: 4px; }
.cells { display: flex; flex-wrap: wrap; flex: 1; min-width: 0; }
.cell { flex-grow: 1; flex-shrink: 1; flex-basis: 0; min-width: 14em; padding: 0 10px; line-height: 1.55; }
.cell.absent { }
/* a verse's number inside its column: phones only (wider windows have the number column) */
.vn-cell { display: none; color: #a08f6c; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; cursor: pointer; }
.cell.empty { color: #a08f6c; font-style: italic; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; }
.heb { font-family: "Ezra SIL", "Noto Serif Hebrew", serif, "Gentium"; font-size: 25px; line-height: 1.75; text-align: right; }
.grc { font-family: "Gentium", serif, "Ezra SIL"; font-size: 19px; }
.lat { font-family: "Gentium", serif, "Ezra SIL"; }
.heading { font-family: sans-serif, "Ezra SIL", "Gentium"; font-weight: bold; font-size: 13px; color: #4b6b3a; padding: 2px 0 4px 0; }
.ownref { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #a08f6c; }

.w { }
.w.sel { background: #f1cf6b; }
.w.lit { background: #dfe9cb; }
.w.qere { color: #6b5a8a; font-size: 80%; }
.w.ketiv { color: #7a6a55; }
.w.supplied { font-style: italic; color: #6d6455; }
sup.fn { color: #4b6b3a; font-size: 11px; font-family: sans-serif, "Ezra SIL", "Gentium"; }

.cards { display: flex; flex-wrap: wrap; gap: 6px; }
.card {
  display: flex; flex-direction: column; align-items: center;
  padding: 4px 6px; border: 1px solid #e6dcc4; border-radius: 6px; background: #fffdf8; min-width: 3em;
}
.card.sel { background: #f6dc8e; border-color: #d9b44a; }
.card.lit { background: #e6efd5; }
.c-word { line-height: 1.6; }
.c-translit, .c-gloss, .c-strongs, .c-morph { font-family: sans-serif, "Ezra SIL", "Gentium"; text-align: center; }
.c-translit { font-size: 12px; color: #6d6455; font-style: italic; }
.c-gloss { font-size: 13px; color: #2b2620; }
.c-strongs { font-size: 11px; color: #4b6b3a; }
.c-morph { font-size: 10px; color: #a08f6c; }

.p-head { display: flex; align-items: center; justify-content: space-between; }
.s-word { font-size: 26px; }
.s-word.heb { font-size: 34px; }
.close { font-size: 18px; padding: 0 8px; }
.p-sub { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; padding-bottom: 8px; border-bottom: 1px solid #e3d8bf; }
.p-row { display: flex; gap: 8px; padding: 5px 0; align-items: baseline; flex-wrap: wrap; }
.p-k { width: 7.5em; flex-shrink: 0; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; }
.p-v { flex: 1; min-width: 0; }
.p-row.small { font-size: 13px; }
.p-row.note .p-v { color: #4f3d1c; }
.p-code { font-family: monospace, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; padding-left: 8.1em; }
.p-sec { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #4b6b3a; font-weight: bold; padding-top: 12px; padding-bottom: 4px; border-bottom: 1px solid #e3d8bf; }
.renderings { padding-top: 4px; }
.rend { display: flex; justify-content: space-between; padding: 1px 0; }
.rend-n { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; }
.rend.more { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; }
button.link { background: none; border: none; color: #3f6a8a; padding: 0 4px 0 0; text-decoration: underline; font-size: 14px; }

.results-head { padding: 10px 12px; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; border-bottom: 1px solid #e3d8bf; }
.hit { padding: 8px 12px; border-bottom: 1px solid #efe7d6; }
.hit-ref { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; }
.hit-text { line-height: 1.5; }
.hit-text.heb { font-size: 22px; }
.hit-text b { color: #7a3d12; }
.muted { color: #8a7f6a; }

.vnum { cursor: pointer; }
.row.picked { background: #dde8f2; }
.row.hl-yellow, .hl-yellow { background: #fbeaa0; }
.row.mk-yellow { border-left: 4px solid #d9b44a; } .swatch-box.mk-yellow { border-color: #d9b44a; }
.row.ul-yellow .cell { text-decoration: underline; text-decoration-color: #d9b44a; text-decoration-thickness: 2px; }
.row.hl-green, .hl-green { background: #d9ecc6; }
.row.mk-green { border-left: 4px solid #7fae5f; } .swatch-box.mk-green { border-color: #7fae5f; }
.row.ul-green .cell { text-decoration: underline; text-decoration-color: #7fae5f; text-decoration-thickness: 2px; }
.row.hl-teal, .hl-teal { background: #cbe9e3; }
.row.mk-teal { border-left: 4px solid #4a9e90; } .swatch-box.mk-teal { border-color: #4a9e90; }
.row.ul-teal .cell { text-decoration: underline; text-decoration-color: #4a9e90; text-decoration-thickness: 2px; }
.row.hl-pink, .hl-pink { background: #f7d6e2; }
.row.mk-pink { border-left: 4px solid #d77fa0; } .swatch-box.mk-pink { border-color: #d77fa0; }
.row.ul-pink .cell { text-decoration: underline; text-decoration-color: #d77fa0; text-decoration-thickness: 2px; }
.row.hl-purple, .hl-purple { background: #e4dcf3; }
.row.mk-purple { border-left: 4px solid #9a84c9; } .swatch-box.mk-purple { border-color: #9a84c9; }
.row.ul-purple .cell { text-decoration: underline; text-decoration-color: #9a84c9; text-decoration-thickness: 2px; }
.row.hl-orange, .hl-orange { background: #fbdcbc; }
.row.mk-orange { border-left: 4px solid #e09a4f; } .swatch-box.mk-orange { border-color: #e09a4f; }
.row.ul-orange .cell { text-decoration: underline; text-decoration-color: #e09a4f; text-decoration-thickness: 2px; }
.row.hl-red, .hl-red { background: #f5c9c2; }
.row.mk-red { border-left: 4px solid #c9604f; } .swatch-box.mk-red { border-color: #c9604f; }
.row.ul-red .cell { text-decoration: underline; text-decoration-color: #c9604f; text-decoration-thickness: 2px; }
.row.hl-grey, .hl-grey { background: #e3e0da; }
.row.mk-grey { border-left: 4px solid #9a948a; } .swatch-box.mk-grey { border-color: #9a948a; }
.row.ul-grey .cell { text-decoration: underline; text-decoration-color: #9a948a; text-decoration-thickness: 2px; }
.mk-text-yellow { color: #d9b44a; font-weight: bold; }
.seg.ul-yellow .w { text-decoration: underline; text-decoration-color: #d9b44a; text-decoration-thickness: 2px; }
.mk-text-green { color: #7fae5f; font-weight: bold; }
.seg.ul-green .w { text-decoration: underline; text-decoration-color: #7fae5f; text-decoration-thickness: 2px; }
.mk-text-teal { color: #4a9e90; font-weight: bold; }
.seg.ul-teal .w { text-decoration: underline; text-decoration-color: #4a9e90; text-decoration-thickness: 2px; }
.mk-text-pink { color: #d77fa0; font-weight: bold; }
.seg.ul-pink .w { text-decoration: underline; text-decoration-color: #d77fa0; text-decoration-thickness: 2px; }
.mk-text-purple { color: #9a84c9; font-weight: bold; }
.seg.ul-purple .w { text-decoration: underline; text-decoration-color: #9a84c9; text-decoration-thickness: 2px; }
.mk-text-orange { color: #e09a4f; font-weight: bold; }
.seg.ul-orange .w { text-decoration: underline; text-decoration-color: #e09a4f; text-decoration-thickness: 2px; }
.mk-text-red { color: #c9604f; font-weight: bold; }
.seg.ul-red .w { text-decoration: underline; text-decoration-color: #c9604f; text-decoration-thickness: 2px; }
.mk-text-grey { color: #9a948a; font-weight: bold; }
.seg.ul-grey .w { text-decoration: underline; text-decoration-color: #9a948a; text-decoration-thickness: 2px; }
.seg.hl-yellow .w { background: #fbeaa0; }
.seg.hl-green .w { background: #d9ecc6; }
.seg.hl-teal .w { background: #cbe9e3; }
.seg.hl-pink .w { background: #f7d6e2; }
.seg.hl-purple .w { background: #e4dcf3; }
.seg.hl-orange .w { background: #fbdcbc; }
.seg.hl-red .w { background: #f5c9c2; }
.seg.hl-grey .w { background: #e3e0da; }
.swatches { flex-basis: 100%; }
.chip { font-size: 13px; padding: 3px 10px; border-radius: 12px; }
.chip.small { font-size: 11px; padding: 1px 8px; border: 1px solid #cbbd9c; }
.chip.on, .swatch.on { font-weight: bold; border-color: #2b2620; }
.filters { padding: 6px 0; }
.search-options { padding: 8px 12px; border-bottom: 1px solid #e3d8bf; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.search-options .group { padding: 2px 0; }
.swatch-box { width: 22px; height: 22px; border-radius: 4px; border: 1px solid #cbbd9c; flex-shrink: 0; }
.label-form { padding: 10px; margin: 6px 0; border: 1px solid #cbbd9c; border-radius: 6px; background: #fffdf8; }
.label-form .group { padding-top: 8px; }
.update-auto { padding-top: 10px; }
.update-auto-label { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; cursor: pointer; }
.nav-small { padding: 2px 8px; }
.note-labels { padding-top: 8px; }
.pop { margin: 6px 0 4px 0; padding: 6px 10px; background: #f6f0e2; border-left: 3px solid #4b6b3a; font-size: 15px; line-height: 1.45; }
.pop-item { padding-bottom: 4px; }
.pop-k { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; }
.pop-close { font-size: 13px; }
.heading-xref { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; padding-bottom: 4px; }
.heading-note { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; font-style: italic; color: #8a7f6a; padding-bottom: 4px; }
.chapter-intro { font-style: italic; font-size: 0.92em; color: #8a7f6a; padding: 2px 0 6px 0; }
sup.xr { padding-left: 1px; }
.row.picked .vnum { color: #2f5674; font-weight: bold; }
.notice {
  padding: 6px 14px; background: #e6efd5; color: #3d6b2a; border-top: 1px solid #c9d9ad;
  font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px;
}
.pickbar {
  display: flex; flex-wrap: wrap; align-items: center; gap: 8px;
  padding: 6px 12px; background: #dde8f2; border-top: 1px solid #b9cde0;
  font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px;
}
.pick-label { font-weight: bold; color: #2f5674; }
.note-row {
  margin-left: 2.2em; padding: 6px 10px; background: #fff7dc; border-left: 3px solid #d9b44a;
  border-bottom: 1px solid #efe7d6; font-size: 16px; line-height: 1.45;
}
.note-ref { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #8a6a1c; }
.note-line { white-space: pre-wrap; min-height: 1em; }
.note-line .b { font-weight: bold; }
.note-line .i { font-style: italic; }
.note-heading { font-weight: bold; font-size: 18px; padding-top: 4px; }
.note-bullet { padding-left: 4px; }
.note-ref-link { color: #3f6a8a; text-decoration: underline; cursor: pointer; }
.note-title { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; }
.note-text {
  display: block; box-sizing: border-box; width: 100%; height: 14em; margin-top: 10px; padding: 8px;
  font-family: "Gentium", serif, "Ezra SIL"; font-size: 16px; line-height: 1.4;
  border: 1px solid #cbbd9c; border-radius: 6px; background: #fffdf8; color: #2b2620;
}
.note-actions { padding-top: 8px; }
.notes-item { align-items: flex-start; }
.small { font-size: 12px; }

.attrib { padding-top: 20px; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #a08f6c; }

.lex-head { padding-top: 6px; }
.lex-lemma { font-size: 22px; }
.lex-lemma.heb { font-family: "Ezra SIL", "Noto Serif Hebrew", serif, "Gentium"; font-size: 26px; }
.lex-translit { font-style: italic; color: #6d6455; }
.lex-gloss { font-weight: bold; }
.lex-pos { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 12px; color: #8a7f6a; padding-top: 2px; }
.lex-def { padding-top: 6px; line-height: 1.5; font-size: 14px; }
.lex-line { }
.lex-line.indent { padding-left: 14px; }
.lex-line.indent.more { padding-left: 42px; }
.lex-run.b { font-weight: bold; }
.lex-run.i { font-style: italic; }
.lex-run.sc, .w.sc { font-size: 0.82em; }
.s-u { text-decoration: underline; }
.s-strike { text-decoration: line-through; }
.s-overline { text-decoration: overline; }
.s-sup { vertical-align: super; font-size: 0.72em; }
.s-sub { vertical-align: sub; font-size: 0.72em; }
.w.b { font-weight: bold; }
.w.i { font-style: italic; }
.pgnum { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 10px; color: #a08f6c; }
.tbl-wrap { overflow-x: auto; padding: 4px 0 12px 0; }
.tbl { display: grid; border-top: 1px solid #e3d8bf; }
.tcell { padding: 4px 8px 4px 6px; border-bottom: 1px solid #e3d8bf; }
.tcell.head { font-weight: bold; background: #f6f0e2; }
.intro-links { display: flex; flex-wrap: wrap; justify-content: center; gap: 4px 14px; padding: 0 0 10px 0; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; }
.matter-view { position: absolute; left: 0; right: 0; top: 0; bottom: 0; z-index: 35; display: flex; flex-direction: column; background: #fbf8f1; color: #2b2620; }
.matter-bar { display: flex; align-items: center; gap: 10px; padding: 6px 8px 6px 14px; border-bottom: 1px solid #e3d8bf; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.matter-title { flex: 1; font-size: 14px; }
button.pic-close.matter-close { color: #2b2620; }
.comm-line.intro-title { text-align: center; font-size: 1.25em; padding-bottom: 4px; }
.matter-body { flex: 1; min-height: 0; overflow-y: auto; padding: 14px 16px 40px 16px; }
.matter-text { max-width: 40em; margin-left: auto; margin-right: auto; }
.lex-run.xref { color: #3f6a8a; text-decoration: underline; }
.hit-text.small { font-size: 14px; line-height: 1.45; }
.texts { padding: 8px 10px; border-bottom: 1px solid #d9ccae; }
.text-group { padding: 2px 0; }
button.cited-group { display: block; margin: 2px 0; }
.texts button.link, button.comm-label { white-space: normal; text-align: left; flex-shrink: 1; max-width: 100%; }
.comm-label { text-align: left; padding: 8px 0 2px 0; }
.comm-line { padding-bottom: 8px; }
.comm-line.head { font-family: sans-serif, "Ezra SIL", "Gentium"; font-weight: bold; font-size: 13px; padding-top: 4px; }
.lex-attr { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 10px; color: #a08f6c; padding-top: 6px; }
/* pictures (SPEC §15): a figure's picture before its caption, and the full-screen viewer */
.pic { display: flex; justify-content: center; padding: 12px 0 6px 0; }
.pic-img { max-width: 100%; max-height: 75vh; width: auto; height: auto; border-radius: 3px; }
.toc-cover { padding: 16px 0 0 0; }
.toc-cover .pic-img { max-width: 60%; max-height: 45vh; }
.caption { font-size: 0.88em; color: #6d6455; }
.caption.short { text-align: center; }
.pic-view { position: absolute; left: 0; right: 0; top: 0; bottom: 0; z-index: 40; display: flex; flex-direction: column; background: #141210; color: #ece6da; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.pic-bar { display: flex; align-items: center; gap: 10px; padding: 6px 8px 6px 14px; }
.pic-alt { flex: 1; font-size: 14px; }
button.pic-close { font-size: 22px; line-height: 1; padding: 4px 12px; color: #ece6da; background: transparent; border: none; }
.pic-stage { flex: 1; min-height: 0; overflow: auto; display: flex; align-items: center; justify-content: center; }
.pic-stage img { width: 100%; height: 100%; object-fit: contain; }
.pic-stage.zoomed { display: block; }
.pic-stage.zoomed img { width: 250%; height: auto; object-fit: fill; }
.pic-foot { font-size: 12px; padding: 6px 14px 10px 14px; color: #b9b0a0; }

.shelf { max-width: 52em; padding: 8px 6px 40px 6px; font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 14px; }
.shelf h2 { font-family: "Gentium", serif, "Ezra SIL"; font-size: 24px; font-weight: normal; }
.shelf h3 { font-size: 13px; color: #4b6b3a; padding-top: 14px; border-bottom: 1px solid #e3d8bf; }
.item { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-bottom: 1px solid #efe7d6; }
.item-main { flex: 1; min-width: 0; }
.item-title { font-family: "Gentium", serif, "Ezra SIL"; font-size: 17px; }
.item-sub { font-size: 12px; color: #6d6455; }
.ok { color: #3d6b2a; }
.warn { color: #8a5a00; }
.bad { color: #a0301e; }
.note { padding: 6px 10px; border-radius: 6px; }
.note.ok { background: #e6efd5; }
.note.bad { background: #f6dcd5; color: #7a2412; }
.source { padding-top: 10px; }
.source-head { font-weight: bold; }
.source-path { font-size: 12px; }
button.primary { background: #4b6b3a; color: #fbf8f1; border-color: #4b6b3a; }
button.danger { background: #a0301e; color: #fbf8f1; border-color: #a0301e; }
.field.wide { width: 26em; }

.wrap { flex-wrap: wrap; }
button.title { background: none; border: none; color: #2b2620; padding: 0 4px; }
.grid { display: flex; flex-wrap: wrap; gap: 6px; padding-top: 4px; }
.cell-btn { text-align: center; font-size: 15px; padding: 8px 4px; }
.books .cell-btn { width: 4.4em; }
.chapters .cell-btn { width: 2.8em; }
.cell-btn.on { background: #4b6b3a; color: #fbf8f1; border-color: #4b6b3a; }
.shelf h3.chooser-book { border-bottom: none; padding-top: 0; font-family: "Gentium", serif, "Ezra SIL"; font-size: 20px; font-weight: normal; color: #2b2620; }
.paras { padding: 4px 4px 0 4px; }
.para { line-height: 1.6; padding: 0 0 8px 0; }
.para-p, .para-cont, .para-pi { }
/* poetry: a verse's lines stay together, the second indented further, and a
   line that wraps hangs 1.5em under its own start */
.para.poetry { padding-bottom: 0; text-indent: -1.5em; padding-left: 2.5em; }
.para.poetry.para-q2, .para.poetry.para-indent2, .para.poetry.para-indentred2 { padding-left: 4em; }
.para.poetry.para-q3 { padding-left: 5.5em; }
.para.poetry.para-selah { padding-left: 5.5em; font-style: italic; }
/* a new stanza, and prose after a poem, get a paragraph's gap */
.para.poetry.para-indent1stline, .para.poetry.para-indentred1stline, .para.poetry.para-list1stline { padding-top: 8px; }
.para.poetry + .para:not(.poetry) { padding-top: 8px; }
.para-pshdg { font-style: italic; }
/* a poem (with its headings) in a wide window: a block as wide as its
   longest line, centred, its lines left-aligned (see .poem in the phone rules) */
.poem { display: flex; justify-content: center; }
.poem-inner { flex: 0 1 auto; min-width: 0; }
.para-b { padding-top: 6px; }
.para-heading { padding-top: 10px; }
.vn-inline { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 11px; color: #a08f6c; cursor: pointer; }
.seg.picked, .seg.picked .w { background: #dde8f2; }
.row.speaking { border-left: 4px solid #4b6b3a; }
.seg.speaking .w { text-decoration: underline; text-decoration-color: #4b6b3a; text-decoration-thickness: 3px; }
.player { background: #e6efd5; border-top-color: #c9d9ad; }
.rate { font-size: 13px; }
.seg.target, .seg.target .w { background: #fbefc9; }
/* continuous reading: each chapter starts with its name */
/* the chapter's title, quiet and small: the header already names the
   place. The space between chapters is at the end of the one before, so a
   chapter scrolled to its top shows its title right under the header. */
.chapter-title { text-align: center; font-size: 1.05em; color: #8a7f6a; letter-spacing: 0.04em; padding: 6px 0 4px 0; }
.chapter { padding-bottom: 26px; }
/* a workspace changed since saved: its Save and Undo under it */
.ws-changed { padding: 0 0 10px 0; border-bottom: 1px solid #e3d8bf; }
.next-chapter { padding: 16px 0 4px 2.2em; font-size: 16px; display: flex; gap: 14px; align-items: center; flex-wrap: wrap; }
.cell-btn.read { background: #e6efd5; border-color: #c9d9ad; }
.plan { padding: 2px 0 10px 0; }
.plan-actions { padding-top: 10px; }
.qr { display: inline-flex; flex-direction: column; margin: 8px 0; }
.qr-row { display: flex; height: 4px; }
.invite-text { font-family: monospace, "Ezra SIL", "Gentium"; font-size: 11px; word-break: break-all; background: #f1eadb; padding: 6px 8px; margin: 6px 0; max-width: 40em; }
.conflict { font-family: sans-serif, "Ezra SIL", "Gentium"; font-size: 13px; background: #fff3cd; border-left: 3px solid #d9b44a; padding: 4px 8px; margin: 4px 0; }
.wrap-btn { white-space: normal; text-align: left; max-width: 100%; box-sizing: border-box; }
.device-row { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: baseline; padding: 6px 0; border-bottom: 1px solid #efe7d6; }
.plan p { margin: 4px 0; }
.plan-meta { font-size: 13px; color: #8a7f6a; }
.plan-day { align-items: center; padding-top: 8px; }
.plan-day h4 { font-size: 14px; margin: 0; min-width: 9em; text-align: center; }
.plan-reading { display: flex; gap: 10px; align-items: center; padding: 3px 0; font-size: 16px; }
.tick { width: 1.9em; height: 1.9em; padding: 0; text-align: center; }
.tick.on { background: #4b6b3a; color: #fbf8f1; border-color: #4b6b3a; }
.meter { height: 8px; background: #efe6d2; border-radius: 4px; margin: 6px 0; max-width: 30em; }
.meter.small { height: 5px; margin: 2px 0 0 0; flex-basis: 100%; }
.meter-fill { height: 100%; background: #4b6b3a; border-radius: 4px; }
.book-progress { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; padding: 4px 0; max-width: 30em; }
.sample { font-family: "Gentium", serif, "Ezra SIL"; font-size: 17px; line-height: 1.55; padding: 10px 2px; }
.onboard { max-width: 40em; padding: 40px; font-family: sans-serif, "Ezra SIL", "Gentium"; }
.onboard pre { background: #f1eadb; padding: 10px; white-space: pre-wrap; }

@media (max-width: 760px) {
  body { font-size: 16px; }
  .body { flex-direction: column; }
  .panel { width: auto; max-height: 45vh; border-left: none; border-top: 1px solid #d9ccae; }
  .panel.tall { width: auto; max-height: 62vh; }
  .divider { width: auto; height: 18px; cursor: row-resize; border-left: none; border-top: 1px solid #d9ccae; }
  .divider .grip { width: 40px; height: 4px; }
  .divider + .panel { border-top: none; }
  .work { border-left: none; border-top: 1px solid #d9ccae; }
  .divider + .work { border-top: none; }
  .field { width: 6.5em; }
  .field.wide { width: 11em; }
  .bar { gap: 6px; padding: 6px 8px; }
  .title { min-width: 6em; }
  /* phones: Bibles side by side, verse by verse, each verse starting with
     its number (no number column), the Bibles named at the top */
  .cells { flex-wrap: nowrap; }
  .cell { min-width: 0; padding: 2px 7px; }
  .reading:not(.interlinear) .row > .vnum, .reading:not(.interlinear) .colheads > .vnum { display: none; }
  .reading:not(.interlinear) .vn-cell { display: inline; }
  .colhead { min-width: 0; padding: 0 7px 4px 7px; }
  .row.picked .vn-cell { color: #2f5674; font-weight: bold; }
  /* interlinear: the cards need the whole width, the translation below */
  .reading.interlinear .cells { flex-wrap: wrap; }
  .reading.interlinear .cell { flex-basis: 100%; }
  .reading.interlinear .colheads { display: none; }
  /* phones: the whole width, with room at the edges to tap verse numbers
     and words there */
  .reading.single { width: auto; min-width: 0; }
  .poem { display: block; }
  .main { padding-left: 14px; padding-right: 14px; }
  .heb { font-size: 23px; }
  .note-text { height: 7em; }
  /* a note in a list: its buttons under its text, which keeps the width */
  .item.notes-item { flex-wrap: wrap; }
  .notes-item .item-main { flex-basis: 100%; }
}
"#;

/// The dark theme: each colour of [`CSS`] and its dark counterpart. Text
/// colours get lighter, backgrounds and borders darker; filled buttons
/// (green, red) become light with dark text.
const DARK: &[(&str, &str)] = &[
    // backgrounds
    ("#fbf8f1", "#1f1c18"),
    ("#fffdf8", "#2a2620"),
    ("#efe6d2", "#2b2721"),
    ("#f6f0e2", "#25221d"),
    ("#f1eadb", "#2d2923"),
    ("#fff3cd", "#3a3220"),
    ("#fbefc9", "#3d3521"),
    ("#fff7dc", "#332d1e"),
    ("#e6efd5", "#26321f"),
    ("#dde8f2", "#1f2b36"),
    ("#f6dcd5", "#3d2420"),
    ("#f6dc8e", "#5a4a1c"),
    ("#f1cf6b", "#6b5518"),
    ("#dfe9cb", "#34442a"),
    ("#fbeaa0", "#4a4120"),
    ("#f2cd5c", "#7a6424"),
    ("#b04a2a", "#e0896c"),
    ("#d9ecc6", "#2c3d26"),
    ("#f7d6e2", "#47283a"),
    ("#e4dcf3", "#352d4a"),
    ("#cbe9e3", "#20403b"),
    ("#fbdcbc", "#4a3320"),
    ("#f5c9c2", "#4a2420"),
    ("#e3e0da", "#3a3733"),
    // the picture viewer: dark in both themes, a shade darker in the dark one
    ("#141210", "#100e0c"),
    ("#ece6da", "#e4ddd0"),
    ("#b9b0a0", "#aca392"),
    // borders
    ("#e3d8bf", "#3a352d"),
    ("#efe7d6", "#2f2b25"),
    ("#d9ccae", "#453e33"),
    ("#cbbd9c", "#5a5141"),
    ("#e6dcc4", "#3d372e"),
    ("#e8d48a", "#5c4d22"),
    ("#c9d9ad", "#3e5232"),
    ("#b9cde0", "#34475a"),
    ("#d9b44a", "#a8893a"),
    ("#7fae5f", "#6f9a55"),
    ("#4a9e90", "#5fb3a5"),
    ("#d77fa0", "#c9819c"),
    ("#9a84c9", "#a593d6"),
    ("#e09a4f", "#d08a45"),
    ("#c9604f", "#d77a69"),
    ("#9a948a", "#8a857c"),
    // text
    ("#2b2620", "#e8e1d3"),
    ("#8a7f6a", "#a39a88"),
    ("#a08f6c", "#8f8270"),
    ("#6d6455", "#b3a993"),
    ("#4b6b3a", "#9cc283"),
    ("#a0301e", "#e88a76"),
    ("#3f6a8a", "#8fbde0"),
    ("#3d6b2a", "#a3cf8a"),
    ("#2f5674", "#9cc4e6"),
    ("#8a6a1c", "#d4b45c"),
    ("#8a5a00", "#e0b050"),
    ("#7a6a55", "#b8a88f"),
    ("#7a3d12", "#f0a070"),
    ("#7a2412", "#f0a08c"),
    ("#6b5a8a", "#b8a6dc"),
    ("#6b4e00", "#e8cc70"),
    ("#4f3d1c", "#d8c49a"),
];

static SCALE_MILLI: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);

/// Set the scale Blitz draws at (device pixels per CSS pixel), before the
/// first render.
pub fn set_scale(scale: f64) {
    SCALE_MILLI.store((scale * 1000.0).round().clamp(250.0, 8000.0) as u32, std::sync::atomic::Ordering::Relaxed);
}

fn scale() -> f64 {
    SCALE_MILLI.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0
}

/// The border width to write for a 1px line at this scale.
///
/// Stylo snaps border widths down to whole device pixels, in steps of
/// `trunc(60 / scale)` app units (60 to a CSS pixel), and Blitz then rounds
/// layout to whole CSS pixels. At 2.625 (a common phone) 1px snaps to 0.73,
/// which rounds to 0 on some edges, and Blitz then draws none of the border.
/// The smallest step at or above one CSS pixel never rounds to 0: 1.1px at
/// 2.625, exactly 1px at 1, 2 and 3.
pub fn hairline(scale: f64) -> f64 {
    let au = ((60.0 / scale) as i32).max(1);
    let steps = (60 + au - 1) / au;
    (steps * au) as f64 / 60.0
}

/// The stylesheet for a text size (a percentage) and theme: every
/// `font-size` in px is scaled, 1px borders widened as [`hairline`] says,
/// and in the dark theme every colour swapped.
pub fn css(text_size: u32, dark: bool) -> String {
    css_at(text_size, dark, scale())
}

fn css_at(text_size: u32, dark: bool, scale: f64) -> String {
    let mut out = String::with_capacity(CSS.len() + 64);
    let mut rest = CSS;
    const KEY: &str = "font-size: ";
    while let Some(i) = rest.find(KEY) {
        let (head, tail) = rest.split_at(i + KEY.len());
        out.push_str(head);
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        match (tail[..digits].parse::<u32>(), tail[digits..].starts_with("px")) {
            (Ok(px), true) => {
                out.push_str(&format!("{}px", (px * text_size + 50) / 100));
                rest = &tail[digits + 2..];
            }
            _ => rest = tail,
        }
    }
    out.push_str(rest);
    let h = hairline(scale);
    if h != 1.0 {
        out = out.replace(": 1px solid", &format!(": {}px solid", format!("{h:.4}").trim_end_matches('0')));
    }
    if dark {
        for (light, dark) in DARK {
            out = out.replace(light, dark);
        }
    }
    out
}

/// The whole stylesheet for these settings: [`css`] in the chosen font,
/// then [`reading_css`].
pub fn page_css(st: &barley_core::Settings, dark: bool) -> String {
    with_font(&css(st.text_size, dark), st.font) + &reading_css(st, dark)
}

/// The font stack for text read in this typeface.
fn font_stack(font: barley_core::Font) -> &'static str {
    match font {
        barley_core::Font::Gentium => r#""Gentium", serif"#,
        // Gentium after the system's face, for letters it lacks
        barley_core::Font::Serif => r#"serif, "Gentium""#,
        barley_core::Font::Sans => r#"sans-serif, "Gentium""#,
    }
}

/// Text read (set in Gentium in [`CSS`]) in another typeface. Greek keeps
/// Gentium, which has every accent; Hebrew has its own font.
fn with_font(css: &str, font: barley_core::Font) -> String {
    if font == barley_core::Font::Gentium {
        return css.to_string();
    }
    css.replace(r#"font-family: "Gentium", serif"#, &format!("font-family: {}", font_stack(font))) + r#" .grc { font-family: "Gentium", serif, "Ezra SIL"; }"#
}

/// What the reading settings add: red letters, the line spacing of Bible
/// text (a percentage of the font size) and the side margins.
pub fn reading_css(st: &barley_core::Settings, dark: bool) -> String {
    let lh = st.line_spacing as f64 / 100.0;
    let m = st.margins;
    let mut out = format!(" .cell {{ line-height: {lh:.2}; }} .cell.heb {{ line-height: {:.2}; }} .main {{ padding-left: {m}px; padding-right: {m}px; }} .pane-scroll {{ padding-left: {}px; padding-right: {}px; }}", lh + 0.2, m + 2, m + 2);
    let red_letters = st.red_letters;
    if red_letters {
        out.push_str(" .w.wj { color: #a0301e; }");
    }
    if dark {
        for (light, dark) in DARK {
            out = out.replace(light, dark);
        }
    }
    out
}

/// Space taken by the system on each side, in CSS pixels (Android dp):
/// status bar, gesture or button bar, and display cutouts.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Insets {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl Insets {
    /// Used until Android reports the real sizes: room for typical bars.
    pub const TYPICAL: Insets = Insets { top: 40, right: 0, bottom: 48, left: 0 };

    /// Read `MainActivity.insets()`: "top right bottom left" in dp.
    /// Anything else, or a side larger than a phone could plausibly need,
    /// is refused.
    pub fn parse(s: &str) -> Option<Insets> {
        let v: Vec<u32> = s.split_whitespace().map(|x| x.parse().ok()).collect::<Option<_>>()?;
        match v[..] {
            [top, right, bottom, left] if v.iter().all(|&x| x <= 400) => Some(Insets { top, right, bottom, left }),
            _ => None,
        }
    }

    /// Padding that keeps the bars, the text and the buttons clear of them.
    /// Android draws apps edge to edge, and Blitz has no
    /// `env(safe-area-inset-*)`.
    pub fn css(&self) -> String {
        let Insets { top, right, bottom, left } = *self;
        format!(
            ".app {{ padding-left: {left}px; padding-right: {right}px; }} .hbar, .body.cols .work-head {{ padding-top: {}px; }} .main {{ padding-bottom: {}px; }} .panel {{ padding-bottom: {}px; }} .body.with-panel .main {{ padding-bottom: 12px; }} .pickbar, .notice {{ padding-bottom: {}px; }} .fs-exit {{ top: {}px; }} .app.full .main {{ padding-top: {}px; }} .pic-view, .matter-view {{ padding-top: {top}px; padding-bottom: {bottom}px; }}",
            top + 2,
            (bottom + 16).max(40),
            bottom + 12,
            bottom + 6,
            top + 6,
            top,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours(css: &str) -> std::collections::BTreeSet<String> {
        css.match_indices('#').map(|(i, _)| css[i..].chars().take(7).collect::<String>()).filter(|c| c[1..].chars().all(|x| x.is_ascii_hexdigit())).collect()
    }

    #[test]
    fn every_colour_has_a_dark_one() {
        let light: std::collections::BTreeSet<_> = DARK.iter().map(|(l, _)| l.to_string()).collect();
        let missing: Vec<_> = colours(CSS).into_iter().filter(|c| !light.contains(c)).collect();
        assert!(missing.is_empty(), "add these to DARK: {missing:?}");
        let dark: std::collections::BTreeSet<_> = DARK.iter().map(|(_, d)| d.to_string()).collect();
        assert!(light.is_disjoint(&dark), "a dark colour must not be swapped again");
        let themed = css(100, true);
        assert!(colours(&themed).iter().all(|c| dark.contains(c)), "only dark colours left");
        assert_eq!(css(100, false), CSS);
    }

    #[test]
    fn hairlines_never_round_to_nothing() {
        for (scale, want) in [(1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (2.625, 1.1), (2.75, 1.05), (3.5, 68.0 / 60.0), (1.5, 80.0 / 60.0)] {
            let h = hairline(scale);
            assert!((h - want).abs() < 1e-9, "{scale}: {h}");
            // what Stylo makes of it: whole steps of trunc(60 / scale) app units
            let au = (60.0 / scale) as i32;
            let snapped = ((h * 60.0).round() as i32 / au * au) as f64 / 60.0;
            assert!((1.0..1.5).contains(&snapped), "{scale}: snapped to {snapped}");
        }
        assert!(css_at(100, false, 2.625).contains("border: 1.1px solid #cbbd9c") && !css_at(100, false, 2.625).contains(": 1px solid"));
        assert_eq!(css_at(100, false, 2.0), CSS);
    }

    #[test]
    fn fonts_and_margins() {
        use barley_core::{Font, Settings};
        let gentium = page_css(&Settings::default(), false);
        assert!(gentium.contains(r#"body {
  background: #fbf8f1; color: #2b2620;
  font-family: "Gentium", serif"#));
        assert!(gentium.contains(".main { padding-left: 12px; padding-right: 12px; }"));
        let sans = page_css(&Settings { font: Font::Sans, margins: 48, ..Default::default() }, false);
        assert!(sans.contains(r#"font-family: sans-serif, "Gentium", "Ezra SIL"; font-size: 17px;"#), "the text read");
        assert!(sans.contains(r#" .grc { font-family: "Gentium", serif, "Ezra SIL"; }"#), "Greek keeps Gentium");
        assert!(sans.contains(r#".heb { font-family: "Ezra SIL""#), "Hebrew keeps its font");
        assert!(sans.contains(".main { padding-left: 48px; padding-right: 48px; }"));
        assert!(page_css(&Settings { font: Font::Serif, ..Default::default() }, false).contains(r#"font-family: serif, "Gentium", "Ezra SIL""#));
    }

    #[test]
    fn text_sizes_scale() {
        let big = css(150, false);
        assert!(big.contains("font-family: \"Gentium\", serif, \"Ezra SIL\"; font-size: 26px;") && big.contains(".title { font-family: \"Gentium\", serif, \"Ezra SIL\"; font-size: 30px;"));
        assert!(big.contains(".w.qere { color: #6b5a8a; font-size: 80%; }"), "percentages are relative already");
        assert_eq!(big.matches("font-size: ").count(), CSS.matches("font-size: ").count());
    }

    #[test]
    fn insets() {
        assert_eq!(Insets::parse("24 0 48 0"), Some(Insets { top: 24, right: 0, bottom: 48, left: 0 }));
        assert_eq!(Insets::parse(" 0 48 0 32\n"), Some(Insets { top: 0, right: 48, bottom: 0, left: 32 }));
        for bad in ["", "24 0 48", "24 0 48 0 0", "24 0 -1 0", "24 0 x 0", "24 0 4000 0"] {
            assert_eq!(Insets::parse(bad), None, "{bad:?}");
        }
        let css = Insets { top: 24, right: 0, bottom: 20, left: 30 }.css();
        assert!(css.contains(".hbar, .body.cols .work-head { padding-top: 26px; }") && css.contains(".main { padding-bottom: 40px; }"), "{css}");
        assert!(css.contains(".app { padding-left: 30px; padding-right: 0px; }") && css.contains(".pickbar, .notice { padding-bottom: 26px; }"), "{css}");
    }
}
