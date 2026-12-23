from ui import *
import data as D
QN=len([t for t in D.T if t['kind']=='expense' and not t['cat']])
FL='<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=IBM+Plex+Mono:wght@400;500;600&display=swap">\n<style>\nbody{margin:0}\n</style>'
def comp(title,body,script,props,w,h):
    props=dict(props); props['$preview']={'width':w,'height':h}
    return f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{FL}
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{json.dumps(props)}'>
{script}
</script>
</body>
</html>
'''
# ---------- AppBar
appbar=f'''<div style="height: 44px; display: flex; align-items: center; font-family: {FONT}; font-size: 13px; color: {INK}; background: #FFFFFF">
<a href="Main.dc.html" style="width: 224px; flex: none; box-sizing: border-box; padding: 0 14px; display: flex; align-items: center; gap: 9px; color: {INK}; text-decoration: none">
<span style="width: 22px; height: 22px; border-radius: 3px; background: {INK}; color: #FFFFFF; font-size: 13px; font-weight: 700; display: flex; align-items: center; justify-content: center">H</span>
<span style="font-size: 14px; font-weight: 700; letter-spacing: 0.08em">HARVEST</span>
</a>
<div style="display: flex; align-items: center; gap: 8px; padding-left: 20px; flex: none">
<span style="font-weight: 600">Ellis Rental</span>
<span style="color: {LINE2}">/</span>
<label for="ab-year" style="color: {T2}">Tax year</label>
<select id="ab-year" style="{FIELD}; height: 28px; font-weight: 600; padding: 0 4px"><option>2026</option><option selected="selected">2025</option><option>2024</option><option>2023</option></select>
</div>
<div style="flex: 1 1 auto; display: flex; justify-content: flex-end; align-items: center; gap: 10px; padding: 0 14px; min-width: 0">
<div style="position: relative; flex: 0 1 360px; min-width: 0; display: flex; align-items: center">
<span style="position: absolute; left: 8px; top: 6px; color: {T3}; display: flex">{ic('search',16)}</span>
<input type="search" aria-label="Search all records" placeholder="Search merchant, amount or file name" style="{FIELD}; height: 28px; width: 100%; padding-left: 30px">
</div>
<a href="Documents.dc.html" style="{B1}; height: 28px">{ic('plus',15)}Add documents</a>
</div>
</div>'''
write('AppBar.dc.html',comp('Application bar',appbar,STATIC,{},1440,44))
# ---------- Nav
ITEMS=[('RECORDS',[('overview','Overview','Main.dc.html',''),('documents','Documents','Documents.dc.html','4'),('review','Needs review','Review.dc.html',str(QN)),('transactions','Transactions','Transactions.dc.html','')]),
('YEAR END',[('taxforms','Tax forms','TaxForms.dc.html',''),('reports','Reports','Reports.dc.html',''),('export','Export for accountant','Export.dc.html','')]),
('APPLICATION',[('settings','Settings','Settings.dc.html','')])]
nav=f'<nav aria-label="Main" style="width: 224px; box-sizing: border-box; padding: 12px 8px; display: flex; flex-direction: column; gap: 16px; font-family: {FONT}; font-size: 13px; color: {INK}">'
for sec,its in ITEMS:
    nav+=f'<div style="display: flex; flex-direction: column; gap: 1px"><div style="padding: 0 8px 5px; font-size: 11px; line-height: 14px; font-weight: 700; letter-spacing: 0.07em; color: {T3}">{sec}</div>'
    for k,l,h,n in its:
        badge=f'<span style="margin-left: auto; font-size: 12px; font-weight: 600; color: {T2}; font-variant-numeric: tabular-nums">{n}</span>' if n else ''
        nav+=f'<a class="nav" href="{h}" aria-current="{{{{ cur.{k} }}}}" style="display: flex; align-items: center; gap: 9px; height: 32px; padding: 0 8px; border-radius: 4px; color: {INK}; text-decoration: none; background-color: {{{{ bg.{k} }}}}; font-weight: {{{{ fw.{k} }}}}">{ic(k,17)}<span>{l}</span>{badge}</a>'
    nav+='</div>'
nav+='</nav>'
keys=[k for _,its in ITEMS for k,_,_,_ in its]
navjs='''class Component extends DCLogic {
  renderVals() {
    var c = this.props.current || 'overview', keys = %s, bg = {}, fw = {}, cur = {};
    keys.forEach(function (k) { bg[k] = k === c ? '#FFFFFF' : 'transparent'; fw[k] = k === c ? 700 : 500; cur[k] = k === c ? 'page' : 'false'; });
    return { bg: bg, fw: fw, cur: cur };
  }
}'''%js(keys)
write('Nav.dc.html',comp('Navigation',nav,navjs,{'current':{'editor':'enum','options':keys,'default':'overview'}},224,420))
# ---------- StatusBar
def seg(i,t): return f'<span style="display: flex; align-items: center; gap: 6px; white-space: nowrap">{ic(i,14)}{t}</span>'
sb=f'''<div style="height: 26px; display: flex; align-items: center; gap: 22px; padding: 0 14px; font-family: {FONT}; font-size: 12px; color: {T2}; background: #FFFFFF; overflow: hidden">
{seg('lock','Records encrypted on this PC')}
{seg('folder','Inbox folder: Documents\\HARVEST Inbox, watching')}
{seg('drive','Last backup: today 9:12 AM to E:\\')}
<span style="margin-left: auto; white-space: nowrap">Sample data, Feb 20, 2026</span>
</div>'''
write('StatusBar.dc.html',comp('Status bar',sb,STATIC,{},1440,26))
