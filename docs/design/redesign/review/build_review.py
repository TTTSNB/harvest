"""Builds review/index.html: one self-contained page with the ten screens, tour and feedback panel.
Run: uv run --with pillow python review/build_review.py"""
import re,json,base64,io,pathlib
from PIL import Image
R=pathlib.Path(__file__).resolve().parent; P=R.parent/'project'
MAP={'#16202E':'#2A1A14','#465366':'#5A463A','#5C6878':'#6E5A4C','#DCE1E8':'#E8DECC','#B9C2CE':'#CDB98F','#F3F5F7':'#F7F2E8','#1B5FAD':'#14605F','#134680':'#0D4544','#E7EFF9':'#E1EFEB','#F7F8FA':'#FBF7ED','#F1F5FA':'#F8F2E4','#ECEFF3':'#F0E8D9','#1D6843':'#46600F','#E4F1EA':'#EBF1D8','#B9D8C6':'#C6D39C','#FBEFD9':'#FBE8C4','#FAE8E5':'#F9E1D9','#EEF1F4':'#F1EADC','#E3E7EC':'#E8DECC','#DDE2E9':'#E8DECC','#DDE3EA':'#F0E8D9','#8A95A5':'#8F7C6B','#FBFCFD':'#FDFAF3','#EBEEF2':'#F1EADC'}
def recolor(s):
    s=re.sub('#[0-9A-Fa-f]{6}',lambda m:MAP.get(m[0].upper(),m[0]),s)
    return s.replace('rgba(22, 32, 46','rgba(42, 26, 20')
SC=dict(Main=('overview','Overview','autumn'),Documents=('documents','Documents','spring'),Review=('review','Needs review','summer'),Transactions=('transactions','Transactions','summer'),Detail=('detail','Transaction detail','summer'),TaxForms=('taxforms','Tax forms','winter'),Reports=('reports','Reports','winter'),Export=('exporting','Export for accountant','autumn'),Settings=('preferences','Settings','winter'),Setup=('setup','First-time setup','spring'))
EMB='<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="#A87B2D"><circle cx="14" cy="14" r="13"></circle><circle cx="14" cy="14" r="9.5" stroke-width="3" stroke-dasharray="1.6 1.7"></circle><path d="M14 20V11M14 15c-3 0-4-2-4-4 3 0 4 2 4 4zM14 13c0-3 2-4 4-4 0 3-2 4-4 4z" stroke="#7A2E17" stroke-width="1.4"></path></svg>'
LOGO=re.compile(r'<span style="width: 22px; height: 22px; border-radius: 3px; background: #2A1A14[^>]*>H</span>')
def load(n):
    s=(P/(n+'.dc.html')).read_text()
    b=s[s.index('</helmet>')+9:s.index('</x-dc>')].strip()
    j=re.search(r'<script type="text/x-dc"[^>]*>(.*?)</script>',s,re.S)[1]
    if n=='Nav':
        f=lambda t:t.replace('#16202E','#F6E9CF').replace('#5C6878','#DDBB78').replace('#465366','#F0D9A8').replace("'#FFFFFF'","'#6B3A22'")
        return f(b),f(j)
    b,j=recolor(b),recolor(j)
    b,k=LOGO.subn(EMB,b); assert k==(n in('AppBar','Setup')),n
    b=b.replace('letter-spacing: 0.08em">HARVEST','letter-spacing: 0.08em" class="word">HARVEST').replace('height: 100vh; min-height: 640px','height: 100%')
    if n in SC and n!='Setup':
        se=SC[n][2]; a='<div style="background: #F1EADC; border-right: 1px solid #E8DECC; overflow: auto">'
        assert a in b,n; i=b.index(a); e=b.index('</div>',i)
        b=b[:i]+'<div class="rail">'+b[i+len(a):e]+f'<figure class="art {se}" role="img" aria-label="{se.title()}, from The Seasons by Alphonse Mucha, 1896"></figure><div class="cap">{se.title()}. Alphonse Mucha, 1896</div>'+b[e:]
        b=b.replace('border-bottom: 1px solid #CDB98F"><dc-import name="AppBar"','border-bottom: 3px double #B98F3F"><dc-import name="AppBar"').replace('44px minmax(0, 1fr) 26px','47px minmax(0, 1fr) 27px')
    if n=='Main':
        i=b.index('width: 20.8%'); i=b.rindex('<thead>',0,i)+7
        q=[('winter','Jan to Mar'),('spring','Apr to Jun'),('summer','Jul to Sep'),('autumn','Oct to Dec')]
        b=b[:i]+'<tr><th style="width: 20.8%; padding: 0; background: #FBF7ED"><br></th>'+''.join(f'<th scope="colgroup" colspan="3" style="width: 19.8%; padding: 4px 3px 0; background: #FBF7ED"><div class="q {c}"><span>{t}</span></div></th>' for c,t in q)+'</tr>'+b[i:]
    if n=='Setup':
        a='width: 920px; max-width: 100%; min-height: 520px; display: flex">'; assert a in b
        b=b.replace(a,'width: 1180px; max-width: 100%; min-height: 540px; display: flex"><figure class="art spring" style="width: 268px; flex: none; margin: 10px 0 10px 10px" role="img" aria-label="Spring, from The Seasons by Alphonse Mucha, 1896"></figure>')
    return b,j
parts=[]
for n in ['AppBar','Nav','StatusBar',*SC]:
    b,j=load(n)
    parts.append(f'/* {n} */\nDC[{json.dumps(n)}]={{t:{json.dumps(b,ensure_ascii=False)},C:(function(){{{j}\nreturn Component;}})()}};')
code='\n'.join(parts).replace('</script','<\\/script').replace('<!--','<\\!--')
css=''
for s in ['spring','summer','autumn','winter']:
    im=Image.open(R.parent/'art'/(s+'.jpg')).convert('RGB'); w,h=im.size; im=im.crop((6,8,w-6,h-8))
    f=io.BytesIO(); im.save(f,'JPEG',quality=80,optimize=True,progressive=True)
    css+=f'.{s}{{background-image:url(data:image/jpeg;base64,{base64.b64encode(f.getvalue()).decode()})}}\n'
h=(R/'shell.html').read_text()
for k,v in {'/*ART*/':css,'/*SCREENS*/':code,'/*NAMES*/':json.dumps({k:v[:2] for k,v in SC.items()})}.items():
    assert h.count(k)==1,k; h=h.replace(k,v)
(R/'index.html').write_text(h); print(len(h)//1024,'KB')
