from ui import *
import data as D
fm=D.fm; S=D.S
E_={'Guest experience':'Line 15, Supplies','Utilities':'Line 17, Utilities','Professional services':'Line 10, Legal and professional fees','Technology and office':'Line 19, Other','Facility':'Line 14, Repairs','Furnishings':'Line 19, Other','Transport':'Line 6, Auto and travel','Insurance':'Line 9, Insurance','Contractors':'Line 7, Cleaning and maintenance','Rent':'Line 19, Other'}
C_={'Guest experience':'Line 22, Supplies','Utilities':'Line 25, Utilities','Professional services':'Line 17, Legal and professional','Technology and office':'Line 18, Office expense','Facility':'Line 21, Repairs and maintenance','Furnishings':'Line 27a, Other expenses','Transport':'Line 24a, Travel','Insurance':'Line 15, Insurance','Contractors':'Line 11, Contract labor','Rent':'Line 20b, Rent, other property'}
sheets=[['Summary','Income and category totals',12,'','',''],['Income','Every deposit received',S['ninc'],fm(S['inc']),'Line 3, Rents received','Line 1, Gross receipts']]
for c in D.CATS: sheets.append([c,'Filed, with source page',D.CAT[c][0],fm(D.CAT[c][1]),E_[c],C_[c]])
sheets+=[['Split bills','Business share only',12,'$492.00','',''],['Not filed','Still in review, in no total',S['nq'],fm(S['q']),'',''],['Mileage','Trips by store',4,f"{S['miles']:.1f} miles",'',''],['Contractor totals','Paid per person, W-9 status',2,'$1,740.00','',''],['Source index','File and page per figure',S['nfiled']+S['ninc'],'','','']]
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
$HEAD$
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<div style="flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; gap: 12px; min-height: 0">
<section aria-label="Workbook" style="$PANELS$; display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">1. Workbook</h2><span style="$SUB$">Ellis Rental 2025 workbook.xlsx. The same layout as your 2024 workbook, 17 sheets. Totals are formulas.</span></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<table class="t stick" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 22%; $TH$">Sheet</th><th scope="col" style="width: 25%; $TH$">What it holds</th><th scope="col" style="width: 7%; $TH$; text-align: right">Rows</th><th scope="col" style="width: 13%; $TH$; text-align: right">Total</th><th scope="col" style="width: 33%; $TH$">{{ lineHead }}</th></tr></thead><tbody>
<sc-for list="{{ sheets }}" as="r" hint-placeholder-count="17"><tr><th scope="row" style="$TD$; padding: 3px 10px; text-align: left; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.name }}</th><td style="$TD$; padding: 3px 10px; color: $T2$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.what }}</td><td style="$TD$; padding: 3px 10px; text-align: right">{{ r.rows }}</td><td style="$TD$; padding: 3px 10px; text-align: right; font-weight: 600; white-space: nowrap">{{ r.total }}</td><td style="$TD$; padding: 3px 10px; color: {{ r.lc }}; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.line }}</td></tr></sc-for>
</tbody></table></div>
</section>
<section aria-label="Document packet" style="$PANELS$; flex: none">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">2. Document packet</h2><span style="$SUB$">Ellis Rental 2025 documents.zip. Every source file in folders, with an index from each figure to its page.</span></div>
<div style="display: flex"><div style="flex: 1 1 0; padding: 8px 12px; border-right: 1px solid $LINE$"><div style="$LABEL$">Statements</div><div style="font-weight: 700">57 files</div></div><div style="flex: 1 1 0; padding: 8px 12px; border-right: 1px solid $LINE$"><div style="$LABEL$">Receipts</div><div style="font-weight: 700">4 files</div></div><div style="flex: 1 1 0; padding: 8px 12px; border-right: 1px solid $LINE$"><div style="$LABEL$">Tax forms</div><div style="font-weight: 700">2 files</div></div><div style="flex: 1 1 0; padding: 8px 12px; border-right: 1px solid $LINE$"><div style="$LABEL$">W-9s (sensitive)</div><div style="font-weight: 700">1 file</div></div><div style="flex: 1.4 1 0; padding: 8px 12px"><div style="$LABEL$">Left out</div><div style="font-weight: 700">2 files: 1 link, 1 prior-year workbook</div></div></div>
</section>
</div>
<aside aria-label="Before you export" style="flex: none; width: 420px; display: flex; flex-direction: column; gap: 12px; min-height: 0; overflow: auto">
<section style="$PANELS$">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Unresolved items</h2><span style="$SUB$">Export is allowed with these open.</span></div>
$OPEN$
</section>
<section style="$PANELS$">
<div style="padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Export options</h2></div>
<div style="padding: 10px 14px 12px; display: flex; flex-direction: column; gap: 10px">
<div style="display: flex; flex-direction: column; gap: 3px"><label for="xf" style="$LABEL$">Tax-form column in the workbook</label><select id="xf" value="{{ form }}" onChange="{{ setForm }}" style="$FIELD$"><option value="">No column. I will ask my accountant</option><option value="E">Schedule E lines</option><option value="C">Schedule C lines</option></select><div style="$SUB$">Adds a suggested line beside each category for your accountant to confirm. It is a label, not tax advice.</div></div>
<div style="display: flex; flex-direction: column; gap: 3px"><span style="$LABEL$">Saved on this PC</span><div style="display: flex; align-items: center; gap: 8px"><span style="flex: 1 1 auto; min-width: 0; font-family: $MONO$; font-size: 12px; padding: 5px 8px; background: #F7F8FA; border: 1px solid $LINE$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">Documents\\HARVEST Exports\\2025</span><button type="button" style="$B2$; height: 28px">Change</button></div><div style="$SUB$">The copy on this PC is always complete, W-9s included.</div></div>
<div style="display: flex; flex-direction: column; gap: 6px; padding-top: 8px; border-top: 1px solid $LINE$"><span style="$LABEL$">Google Drive copy (optional)</span>
<label style="display: flex; align-items: flex-start; gap: 8px"><input type="checkbox" checked="{{ drive }}" onChange="{{ toggleDrive }}" style="$CHK$; margin-top: 2px"><span>Also upload a copy to my Google Drive<br><span style="$SUB$">You sign in to Google when the export runs. Nothing is uploaded before then.</span></span></label>
<label style="display: flex; align-items: flex-start; gap: 8px; opacity: {{ sensOp }}"><input type="checkbox" checked="{{ sens }}" disabled="{{ sensOff }}" onChange="{{ toggleSens }}" style="$CHK$; margin-top: 2px"><span>Include documents with other people&#39;s tax numbers<br><span style="$SUB$">1 file: W-9 J Rowe.pdf. Left out of the Drive copy unless ticked.</span></span></label></div>
</div></section>

</aside>
</div>
</div>''',HEAD=pagehead('Export for accountant','Produces the 2025 workbook in your usual layout and the packet of documents behind it. Check what is included and what is still open, then export.','<div style="text-align: right; font-size: 12px; line-height: 16px; color: '+T2+'"><div>Last export for 2025: <b style="color: '+INK+'">{{ last }}</b></div><div>{{ runNote }}</div></div><button type="button" onClick="{{ run }}" style="'+B1+'; height: 34px; padding: 0 14px">'+ic('export',16)+' Export 2025 for accountant</button>'),IEXP=ic('export',16),
OPEN=''.join(f'''<div style="display: flex; align-items: center; gap: 10px; padding: 7px 14px; border-bottom: 1px solid {LINE}"><span style="{tagstyle(k)}; min-width: 22px; text-align: center; flex: none">{n}</span><div style="flex: 1 1 auto; min-width: 0"><div style="font-weight: 600; line-height: 18px">{t}</div><div style="{SUB}">{d}</div></div><a href="{h}" style="font-size: 12px; font-weight: 600; flex: none">{l}</a></div>''' for n,k,t,d,h,l in [(S['nq'],'warn','Transactions not filed',f"{fm(S['q'])}, on the Not filed sheet",'Review.dc.html','Review'),(2,'bad','Statements missing','Card 7723 Aug, Store card 1180 Nov','Documents.dc.html','Documents'),(1,'bad','Statement does not add up','Store card 1180 Mar, not counted','Documents.dc.html','Documents'),(5,'warn','W-2 boxes not confirmed','Exported blank until confirmed','TaxForms.dc.html','Tax forms'),(1,'warn','Contractor without a W-9','T. Marsh, shown as missing','Reports.dc.html','Reports')]).replace(f'border-bottom: 1px solid {LINE}"><span style="{tagstyle("warn")}; min-width: 22px; text-align: center; flex: none">1<','border-bottom: 0"><span style="'+tagstyle("warn")+'; min-width: 22px; text-align: center; flex: none">1<'))
overlay=tpl('''<sc-if value="{{ done }}" hint-placeholder-val="{{ false }}"><div style="$OVER$"><div role="dialog" aria-modal="true" aria-label="Export finished" style="$DLG$; width: 520px">
<div><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700">Export finished</h2><div style="$SUB$">Feb 20, 2026, 2:14 PM. Saved in Documents\\HARVEST Exports\\2025.</div></div>
<div style="border: 1px solid $LINE$"><sc-for list="{{ out }}" as="o" hint-placeholder-count="3"><div style="display: flex; gap: 10px; padding: 8px 10px; border-bottom: 1px solid #EEF1F4"><span style="color: $OK$; display: flex; margin-top: 2px">$ICK$</span><div><div style="font-weight: 600">{{ o.t }}</div><div style="$SUB$">{{ o.d }}</div></div></div></sc-for></div>
<div style="padding: 8px 10px; background: $WARNBG$; color: $WARN$; font-weight: 600; border-radius: 3px">Exported with 5 unresolved items. They are listed on the Summary sheet.</div>
<div style="display: flex; justify-content: flex-end; gap: 8px"><button type="button" onClick="{{ close }}" style="$B2$">Open folder</button><button type="button" onClick="{{ close }}" style="$B1$">Done</button></div>
</div></div></sc-if>''',ICK=ic('check',15))
script=JSFM+'''
var SHEETS=@0@;
class Component extends DCLogic {
  constructor(p){ super(p); this.state={form:'E',drive:false,sens:false,done:false,last:''}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var sheets=SHEETS.map(function(r){ var l=s.form==='E'?r[4]:s.form==='C'?r[5]:''; return {name:r[0],what:r[1],rows:r[2],total:r[3],line:l||(s.form&&r[4]?'':''),lc:'#16202E'}; });
    var out=[{t:'Ellis Rental 2025 workbook, Feb 20 2026.xlsx',d:'17 sheets'+(s.form?', with a Schedule '+s.form+' line column':', no tax-form column')+'.'},{t:'Ellis Rental 2025 documents, Feb 20 2026.zip',d:'64 files in folders, with the source index. Complete, W-9 included.'}];
    if(s.drive) out.push({t:'Copy uploaded to Google Drive',d:s.sens?'Workbook and all 64 documents, W-9 included.':'Workbook and 63 documents. 1 W-9 left out.'});
    return { sheets:sheets,lineHead:s.form?'Schedule '+s.form+' line (suggested)':'Tax-form line (not included)',form:s.form,setForm:function(e){ set({form:e.target.value}); },
      drive:s.drive,sens:s.sens,sensOff:!s.drive,sensOp:s.drive?1:0.55,toggleDrive:function(){ set({drive:!s.drive,sens:s.drive?false:s.sens}); },toggleSens:function(){ set({sens:!s.sens}); },
      last:s.last||'None yet',run:function(){ set({done:true,last:'Feb 20, 2026, 2:14 PM'}); },close:function(){ set({done:false}); },done:s.done,out:out,
      runNote:s.drive?'2 files on this PC, copy to Google Drive'+(s.sens?' with the W-9':' without the W-9'):'2 files on this PC. Nothing leaves this PC.' };
  }
}'''
script=script.replace('@0@',js(sheets))
write('Export.dc.html',doc('Export for accountant','export',content,script,overlays=overlay))
