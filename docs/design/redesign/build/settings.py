from ui import *
import data as D
rules=[]
for w,c,cr in [('Lakeland Electric','Utilities','Jan 9, 2024'),('Prairie Gas','Utilities','Jan 9, 2024'),('Brightline Internet','Utilities','Jan 9, 2024'),('StreamBox','Guest experience','Feb 2, 2024'),('Hearth Mutual','Insurance','Jun 5, 2024'),('J. Rowe','Contractors','Mar 11, 2024'),('Fieldway Market','Guest experience','Mar 14, 2025'),('Orchard Grocers','Guest experience','Mar 14, 2025')]:
    L=[t for t in D.T if t['who']==w and t['by']=='Rule']; rules.append([w,c,cr,len(L),D.fm(sum(t['a'] for t in L))])
def sec(title,sub,body): return f'<section style="{PANELS}"><div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 14px; border-bottom: 1px solid {LINE}"><h2 style="{H2}">{title}</h2><span style="{SUB}">{sub}</span></div><div style="padding: 10px 14px 12px; display: flex; flex-direction: column; gap: 8px">{body}</div></section>'
def kv(l,v): return f'<div style="display: flex; justify-content: space-between; gap: 12px; padding: 4px 0; border-bottom: 1px solid #EEF1F4"><span style="color: {T2}; flex: none">{l}</span><span style="font-weight: 600; text-align: right">{v}</span></div>'
path=lambda p:f'<span style="flex: 1 1 auto; min-width: 0; font-family: {MONO}; font-size: 12px; padding: 5px 8px; background: #F7F8FA; border: 1px solid {LINE}; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{p}</span>'
content=tpl('''<div style="padding: 16px 20px 16px; display: flex; flex-direction: column; gap: 12px">
$HEAD$
<div style="display: flex; gap: 12px; align-items: flex-start">
<div style="flex: 1 1 0; min-width: 0; display: flex; flex-direction: column; gap: 12px">
$BACKUP$
$RECOVERY$
$INBOX$
</div>
<div style="flex: 1.25 1 0; min-width: 0; display: flex; flex-direction: column; gap: 12px">
<section style="$PANELS$"><div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Automatic filing rules</h2><span style="$SUB$">{{ ruleSub }}</span></div>
<table class="t" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 23%; $TH$">Merchant or payee</th><th scope="col" style="width: 20%; $TH$">Always filed under</th><th scope="col" style="width: 18%; $TH$">Created</th><th scope="col" style="width: 11%; $TH$; text-align: right">Filed 2025</th><th scope="col" style="width: 14%; $TH$; text-align: right">Amount</th><th scope="col" style="width: 14%; $TH$">Action</th></tr></thead><tbody>
<sc-for list="{{ rules }}" as="r" hint-placeholder-count="8"><tr><th scope="row" style="$TD$; padding: 4px 10px; text-align: left; font-weight: 600; color: {{ r.c }}">{{ r.who }}</th><td style="$TD$; padding: 4px 10px; color: {{ r.c }}">{{ r.cat }}</td><td style="$TD$; padding: 4px 10px; color: $T2$">{{ r.made }}</td><td style="$TD$; padding: 4px 10px; text-align: right; color: {{ r.c }}">{{ r.used }}</td><td style="$TD$; padding: 4px 10px; text-align: right; color: {{ r.c }}">{{ r.amt }}</td><td style="$TD$; padding: 3px 10px"><button type="button" onClick="{{ r.act }}" style="$B2$; height: 24px; padding: 0 8px; font-size: 12px">{{ r.label }}</button></td></tr></sc-for>
</tbody></table>
<div style="padding: 8px 14px; border-top: 1px solid $LINE$; $SUB$">A rule files a merchant without asking, marks it Filed by a rule, and each filing can be undone. Rules are made only by you, when you tick Always file this way. Removing a rule changes nothing already filed.</div></section>
$HELPER$
$TAX$
</div>
</div>
</div>''',HEAD=pagehead('Settings','Where your records are kept and backed up, which merchants are filed without asking, and how documents are read.'),
BACKUP=sec('Backup','Encrypted copies of all records and documents',tpl('''<div style="display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 3px; background: {{ bk.bg }}; color: {{ bk.fg }}; font-weight: 600">{{ bk.text }}</div>
<div>$A$$B$$C$</div>
<div style="display: flex; gap: 8px; align-items: center"><button type="button" onClick="{{ backup }}" style="$B1$">Back up now</button><button type="button" style="$B2$">Change destination</button><button type="button" onClick="{{ toggleLate }}" style="$B3$; margin-left: auto">{{ lateLabel }}</button></div>''',A=kv('Destination','E:\\ (USB drive, 58 GB free)'),B=kv('Last backup','{{ bk.when }}'),C=kv('Schedule','After every change, when the drive is connected'))),
RECOVERY=sec('Recovery sheet','Needed to open a backup on another PC',f'''<div style="line-height: 19px">A backup plus this sheet opens your records on a new PC. Keep the sheet away from this PC. Nobody can replace it for you, including the makers of HARVEST.</div><div>{kv('Printed','Feb 1, 2026')}{kv('Checked','Feb 1, 2026, third pair typed correctly')}</div><div style="display: flex; gap: 8px"><button type="button" style="{B2}">{ic('print',15)} Print again</button></div><div style="{SUB}">Changing the recovery code is not available in this version.</div>'''),
INBOX=sec('Inbox folder','Files saved here are added automatically',f'''<div style="display: flex; align-items: center; gap: 8px">{path('C:\\Users\\Morgan\\Documents\\HARVEST Inbox')}<button type="button" style="{B2}; height: 28px">Change</button></div><label style="display: flex; align-items: flex-start; gap: 8px"><input type="checkbox" checked="checked" style="{CHK}; margin-top: 2px"><span>Move the inbox copy to the Recycle Bin once a file is stored and backed up</span></label><div style="{SUB}">Watching. Last file picked up Feb 3, 2026. Records are encrypted and open with your Windows sign-in.</div>'''),
HELPER=sec('Reading helper','Optional. Off unless you turn it on.',tpl('''<div style="line-height: 19px">Helps read blurry photos and unusual forms. It only suggests a reading, and you confirm it against the page. It runs on this PC and sends nothing anywhere.</div><label style="display: flex; align-items: flex-start; gap: 8px"><input type="checkbox" checked="{{ helper }}" onChange="{{ toggleHelper }}" style="$CHK$; margin-top: 2px"><span>Use the on-device reading helper<br><span style="$SUB$">{{ helperNote }}</span></span></label>''')),
TAX=sec('Tax form for the rental','Labels one column in the export',tpl('''<div style="display: flex; align-items: center; gap: 10px"><label for="tf" style="$LABEL$">Form</label><select id="tf" value="{{ form }}" onChange="{{ setForm }}" style="$FIELD$; flex: 1 1 auto"><option value="">Ask my accountant (no column)</option><option value="E">Schedule E</option><option value="C">Schedule C</option></select></div><div style="$SUB$">HARVEST does not give tax advice. The line beside each category is a suggestion for your accountant to confirm.</div>''')))
script=JSFM+'''
var RULES=@0@;
class Component extends DCLogic {
  constructor(p){ super(p); this.state={off:{},late:false,done:false,helper:false,form:'E'}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var n=RULES.filter(function(r){return !s.off[r[0]];}).length;
    var bk=s.late?{bg:'#FBEFD9',fg:'#8A4F00',text:'Backup is 9 days old. Changes since Feb 11 are only on this PC. Connect the E: drive and back up.',when:'Feb 11, 2026, 4:30 PM'}:{bg:'#E4F1EA',fg:'#1D6843',text:s.done?'Backup finished and verified just now.':'Backed up and verified. Nothing has changed since the last backup.',when:s.done?'Today, 2:14 PM, verified':'Today, 9:12 AM, verified'};
    return { bk:bk,backup:function(){ set({late:false,done:true}); },toggleLate:function(){ set({late:!s.late,done:false}); },lateLabel:s.late?'Show normal state':'Preview overdue state (mockup only)',
      ruleSub:pl(n,'rule')+' active',rules:RULES.map(function(r){ var off=!!s.off[r[0]]; return {who:r[0],cat:off?'Rule removed, will ask again':r[1],made:r[2],used:r[3],amt:r[4],c:off?'#5C6878':'#16202E',label:off?'Undo':'Remove',act:function(){ var o=Object.assign({},s.off); if(off) delete o[r[0]]; else o[r[0]]=true; set({off:o}); }}; }),
      helper:s.helper,toggleHelper:function(){ set({helper:!s.helper}); },helperNote:s.helper?'On. Downloaded, 2.1 GB on this PC.':'Off. Turning it on downloads 2.1 GB once.',form:s.form,setForm:function(e){ set({form:e.target.value}); } };
  }
}'''
script=script.replace('@0@',js(rules))
write('Settings.dc.html',doc('Settings','settings',content,script))
