import json, os
INK='#16202E'; T2='#465366'; T3='#5C6878'; LINE='#DCE1E8'; LINE2='#B9C2CE'; BG='#F3F5F7'; PANEL='#FFFFFF'; RAIL='#EBEEF2'
ACC='#1B5FAD'; ACCD='#134680'; ACCBG='#E7EFF9'
OK='#1D6843'; OKBG='#E4F1EA'; WARN='#8A4F00'; WARNBG='#FBEFD9'; BAD='#A52A1F'; BADBG='#FAE8E5'; NEU='#465366'; NEUBG='#ECEFF3'
FONT="Inter, 'Segoe UI', system-ui, sans-serif"; MONO="'IBM Plex Mono', Consolas, monospace"
P={
'overview':'<rect x="4" y="4" width="7" height="7"></rect><rect x="13" y="4" width="7" height="7"></rect><rect x="4" y="13" width="7" height="7"></rect><rect x="13" y="13" width="7" height="7"></rect>',
'documents':'<path d="M7 3h7l5 5v13H7z"></path><path d="M14 3v5h5"></path>',
'review':'<path d="M4 13l3-8h10l3 8v6H4z"></path><path d="M4 13h5l1 2h4l1-2h5"></path>',
'transactions':'<path d="M4 7h16M4 12h16M4 17h16"></path>',
'taxforms':'<rect x="6" y="5" width="12" height="16" rx="1"></rect><path d="M9 5V3h6v2"></path><path d="M9 13l2 2 4-4"></path>',
'reports':'<path d="M4 4v16h16"></path><path d="M8 16v-5M12 16V8M16 16v-3"></path>',
'export':'<path d="M12 15V4M8 8l4-4 4 4"></path><path d="M5 13v7h14v-7"></path>',
'settings':'<path d="M4 7h10M18 7h2M4 17h2M10 17h10"></path><circle cx="16" cy="7" r="2"></circle><circle cx="8" cy="17" r="2"></circle>',
'search':'<circle cx="11" cy="11" r="6"></circle><path d="M20 20l-4.5-4.5"></path>',
'plus':'<path d="M12 5v14M5 12h14"></path>',
'check':'<path d="M5 12.5l4.5 4.5L19 7.5"></path>',
'alert':'<path d="M12 4l9 16H3z"></path><path d="M12 10v5M12 17.5v.5"></path>',
'lock':'<rect x="5" y="11" width="14" height="9" rx="1"></rect><path d="M8 11V8a4 4 0 018 0v3"></path>',
'folder':'<path d="M3 6h6l2 2h10v11H3z"></path>',
'x':'<path d="M6 6l12 12M18 6L6 18"></path>',
'right':'<path d="M9 5l7 7-7 7"></path>',
'left':'<path d="M15 5l-7 7 7 7"></path>',
'down':'<path d="M5 9l7 7 7-7"></path>',
'drive':'<rect x="3" y="13" width="18" height="6" rx="1"></rect><path d="M5 13l2-8h10l2 8M7 16h.5"></path>',
'info':'<circle cx="12" cy="12" r="9"></circle><path d="M12 11v6M12 7.5v.5"></path>',
'filter':'<path d="M4 5h16l-6 8v6l-4-2v-4z"></path>',
'print':'<path d="M7 9V4h10v5"></path><rect x="4" y="9" width="16" height="8" rx="1"></rect><path d="M7 14h10v6H7z"></path>',
'page':'<rect x="5" y="3" width="14" height="18" rx="1"></rect><path d="M8 8h8M8 12h8M8 16h5"></path>',
}
def ic(n,s=16,c='currentColor',extra=''):
    return f'<svg aria-hidden="true" width="{s}" height="{s}" viewBox="0 0 24 24" fill="none" stroke="{c}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" style="flex: none; {extra}">{P[n]}</svg>'
TAGC={'ok':(OK,OKBG),'warn':(WARN,WARNBG),'bad':(BAD,BADBG),'neu':(NEU,NEUBG),'info':(ACCD,ACCBG)}
def tagstyle(k):
    c,b=TAGC[k]; return f'display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {c}; background: {b}'
def tag(text,k='neu'): return f'<span style="{tagstyle(k)}">{text}</span>'
BTN=f'display: inline-flex; align-items: center; justify-content: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 4px; font-size: 13px; font-weight: 600; white-space: nowrap; box-sizing: border-box; cursor: pointer; font-family: inherit'
B1=f'{BTN}; background: {ACC}; color: #FFFFFF; border: 1px solid {ACC}; text-decoration: none'
B2=f'{BTN}; background: #FFFFFF; color: {INK}; border: 1px solid {LINE2}; text-decoration: none'
B3=f'{BTN}; background: transparent; color: {ACC}; border: 1px solid transparent; padding: 0 6px; text-decoration: none'
FIELD=f'height: 30px; box-sizing: border-box; border: 1px solid {LINE2}; border-radius: 4px; background: #FFFFFF; color: {INK}; padding: 0 8px; font-size: 13px; font-family: inherit'
LABEL=f'font-size: 12px; font-weight: 600; color: {T2}'
PANELS=f'background: {PANEL}; border: 1px solid {LINE}; border-radius: 4px'
H2=f'margin: 0; font-size: 13px; line-height: 20px; font-weight: 700; color: {INK}'
SUB=f'font-size: 12px; line-height: 17px; color: {T3}'
TH=f'text-align: left; font-size: 12px; line-height: 16px; font-weight: 600; color: {T2}; padding: 7px 10px; border-bottom: 1px solid {LINE2}; background: #F7F8FA; white-space: nowrap'
TD=f'padding: 5px 10px; border-bottom: 1px solid {LINE}; font-size: 13px; line-height: 18px; vertical-align: middle'
TF=f'padding: 7px 10px; border-top: 1px solid {LINE2}; font-size: 13px; line-height: 18px; font-weight: 700; background: #F7F8FA'
R='; text-align: right'
def table(cols,rows,foot=None,cls='t',td=TD,th=TH):
    """cols: (label,width%,align) ; rows: list of list of cell html; first cell is row header"""
    h=''.join(f'<th scope="col" style="width: {w}%; {th}{R if a=="r" else ""}">{l or "<br>"}</th>' for l,w,a in cols)
    b=''
    for r in rows:
        b+='<tr>'+''.join((f'<th scope="row" style="{td}; text-align: left; font-weight: 500">{c}</th>' if i==0 else f'<td style="{td}{R if cols[i][2]=="r" else ""}">{c if c!="" else "<br>"}</td>') for i,c in enumerate(r))+'</tr>\n'
    f=''
    if foot: f='<tfoot><tr>'+''.join(f'<td style="{TF}{R if cols[i][2]=="r" else ""}">{c if c!="" else "<br>"}</td>' for i,c in enumerate(foot))+'</tr></tfoot>'
    return f'<table class="{cls}" style="width: 100%; table-layout: fixed">\n<thead><tr>{h}</tr></thead>\n<tbody>\n{b}</tbody>{f}</table>'
def panel(title,body,sub='',right='',pad=True,style=''):
    head=f'<div style="display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 9px 12px; border-bottom: 1px solid {LINE}"><div style="display: flex; align-items: baseline; gap: 10px; min-width: 0"><h2 style="{H2}">{title}</h2>{f"""<span style="{SUB}">{sub}</span>""" if sub else ""}</div>{right}</div>'
    return f'<section style="{PANELS}; display: flex; flex-direction: column; min-width: 0; {style}">{head}{body}</section>'
def pagehead(title,purpose,right=''):
    return f'<header style="display: flex; align-items: flex-end; justify-content: space-between; gap: 24px"><div style="min-width: 0"><h1 style="margin: 0; font-size: 20px; line-height: 26px; font-weight: 700; letter-spacing: -0.01em">{title}</h1><p style="margin: 2px 0 0; font-size: 13px; line-height: 19px; color: {T2}">{purpose}</p></div><div style="display: flex; gap: 8px; align-items: center; flex: none">{right}</div></header>'
HELMET=f'''<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=IBM+Plex+Mono:wght@400;500;600&display=swap">
<style>
body{{margin:0}}
a{{color:{ACC};text-decoration:none}}a:hover{{color:{ACCD}}}
.t{{border-collapse:separate;border-spacing:0;overflow:clip;font-variant-numeric:tabular-nums}}
.t tbody tr:last-child td,.t tbody tr:last-child th{{border-bottom:0}}
.rows tbody tr{{cursor:pointer}}
.rows tbody tr:hover td{{background-color:#F1F5FA}}
.stick thead th{{position:sticky;top:0;z-index:1}}
.stick tfoot td{{position:sticky;bottom:0}}
button,input,select,textarea{{font-family:inherit}}
button:focus-visible,a:focus-visible,input:focus-visible,select:focus-visible{{outline:2px solid {ACC};outline-offset:1px}}
.nav:hover{{background-color:#DDE3EA}}
</style>'''
def doc(title,cur,content,script,props=None,w=1440,h=900,overlays='',bare=False):
    props=dict(props or {}); props['$preview']={'width':w,'height':h}
    dp=json.dumps(props).replace('&','&amp;').replace("'",'&#39;')
    if bare: body=content
    else: body=f'''<div style="height: 100vh; min-height: 640px; display: grid; grid-template-columns: 224px minmax(0, 1fr); grid-template-rows: 44px minmax(0, 1fr) 26px; background: {BG}; color: {INK}; font-family: {FONT}; font-size: 13px; line-height: 20px; position: relative; overflow: hidden; font-variant-numeric: tabular-nums">
<div style="grid-column: 1 / 3; background: #FFFFFF; border-bottom: 1px solid {LINE2}"><dc-import name="AppBar" hint-size="100%,44px"></dc-import></div>
<div style="background: {RAIL}; border-right: 1px solid {LINE}; overflow: auto"><dc-import name="Nav" current="{cur}" hint-size="224px,600px"></dc-import></div>
<main style="min-width: 0; min-height: 0; overflow: auto; display: flex; flex-direction: column">{content}</main>
<div style="grid-column: 1 / 3; background: #FFFFFF; border-top: 1px solid {LINE2}"><dc-import name="StatusBar" hint-size="100%,26px"></dc-import></div>
{overlays}
</div>'''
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
{HELMET}
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{dp}'>
{script}
</script>
</body>
</html>
'''
STATIC='class Component extends DCLogic {\n  renderVals() { return {}; }\n}'
def write(name,html):
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'project',name),'w').write(html); print(name,len(html))
def js(o): return json.dumps(o,separators=(',',':'),ensure_ascii=False)
import re as _re
def tpl(s,**kw):
    g=dict(globals()); g.update(kw)
    return _re.sub(r'\$([A-Za-z0-9_]+)\$',lambda m:str(g[m.group(1)]),s)
def icn(n,s=16): return ic(n,s)
JSFM='''function fm(c){var s=c<0?'-':'';c=Math.abs(Math.round(c));var d=Math.floor(c/100),r=c%100;return s+'$'+String(d).replace(/\\B(?=(\\d{3})+(?!\\d))/g,',')+'.'+(r<10?'0':'')+r;}
function pl(n,w){return n+' '+w+(n===1?'':'s');}
var MON='Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');'''
CHK='width: 15px; height: 15px; margin: 0; accent-color: #1B5FAD; cursor: pointer; vertical-align: middle'
OVER='position: absolute; inset: 0; background: rgba(22, 32, 46, 0.45); display: flex; align-items: center; justify-content: center; z-index: 20'
DLG=f'width: 460px; max-width: 90%; background: #FFFFFF; border: 1px solid {LINE2}; border-radius: 6px; box-shadow: 0 12px 32px rgba(22, 32, 46, 0.25); padding: 18px 20px; display: flex; flex-direction: column; gap: 12px'
