from ui import *
import data as D
fm=D.fm; S=D.S
FN=['Checking 4410','Card 7723','Store card 1180','PayPal','Venmo']
td=TD.replace('padding: 5px 10px','padding: 4px 10px')
inc=table([('Date',10,'l'),('Received from',22,'l'),('Account',17,'l'),('Source document',31,'l'),('Amount',20,'r')],
 [[f"{D.M[t['m']]} {t['d']}",t['who'],D.ACC[t['acc']],f"{FN[t['acc']]}, {D.M[t['m']]} 2025.{'csv' if t['acc']>2 else 'pdf'}",fm(t['a'])] for t in D.INC],
 ['Total','16 deposits','','',fm(S['inc'])],td=td)
tr=D.trips()
mil=table([('Store',34,'l'),('Round trip, miles',22,'r'),('Trips',20,'r'),('Miles',24,'r')],[[w,f'{rt:.1f}',str(n),f'{mi:.1f}'] for w,n,rt,mi in tr],['Total','',str(S['trips']),f"{S['miles']:.1f}"])
don=table([('Date',14,'l'),('Organization',34,'l'),('Source document',32,'l'),('Amount',20,'r')],[['Mar 8','Lakeland Food Bank','Food bank receipt.pdf','$150.00'],['Jun 30','Friends of the Library','Library fund letter.pdf','$75.00'],['Dec 12','Prairie Animal Shelter','Shelter donation.pdf','$200.00']],['Total','3 receipts','','$425.00'])
def tabpane(k,body): return f'<div style="display: {{{{ show.{k} }}}}; flex: 1 1 auto; min-height: 0; overflow: auto">{body}</div>'
con=tpl('''<table class="t" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 16%; $TH$">Name</th><th scope="col" style="width: 17%; $TH$">Work</th><th scope="col" style="width: 13%; $TH$">Paid through</th><th scope="col" style="width: 11%; $TH$; text-align: right">Payments</th><th scope="col" style="width: 14%; $TH$; text-align: right">Paid in 2025</th><th scope="col" style="width: 13%; $TH$">W-9</th><th scope="col" style="width: 16%; $TH$">Action</th></tr></thead><tbody>
<sc-for list="{{ people }}" as="c" hint-placeholder-count="2"><tr><th scope="row" style="$TD$; padding: 7px 10px; text-align: left; font-weight: 600">{{ c.name }}</th><td style="$TD$; padding: 7px 10px">{{ c.work }}</td><td style="$TD$; padding: 7px 10px">{{ c.via }}</td><td style="$TD$; padding: 7px 10px; text-align: right">{{ c.n }}</td><td style="$TD$; padding: 7px 10px; text-align: right; font-weight: 600">{{ c.amt }}</td><td style="$TD$; padding: 7px 10px"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {{ c.tc }}; background: {{ c.tb }}">{{ c.w9 }}</span></td><td style="$TD$; padding: 5px 10px"><button type="button" onClick="{{ c.act }}" style="$B2$; height: 26px; padding: 0 10px">{{ c.actLabel }}</button></td></tr></sc-for>
</tbody><tfoot><tr><td style="$TF$">Total</td><td style="$TF$">2 people</td><td style="$TF$"><br></td><td style="$TF$; text-align: right">9</td><td style="$TF$; text-align: right">$1,740.00</td><td style="$TF$"><br></td><td style="$TF$"><br></td></tr></tfoot></table>''')
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
$HEAD$
<div role="tablist" aria-label="Report" style="display: flex; border-bottom: 1px solid $LINE2$">
<sc-for list="{{ tabs }}" as="t" hint-placeholder-count="4"><button type="button" role="tab" aria-selected="{{ t.on }}" onClick="{{ t.pick }}" style="height: 34px; padding: 0 14px; margin-bottom: -1px; cursor: pointer; font-size: 13px; background: {{ t.bg }}; color: $INK$; font-weight: {{ t.fw }}; border: 1px solid {{ t.bd }}; border-bottom: 1px solid {{ t.bb }}; border-radius: 4px 4px 0 0">{{ t.label }} <span style="color: $T2$; font-weight: 500; margin-left: 4px">{{ t.fig }}</span></button></sc-for>
</div>
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Report table" style="$PANELS$; flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">{{ title }}</h2><span style="$SUB$">{{ sub }}</span></div>
$INC$$MIL$$CON$$DON$
</section>
<aside aria-label="How this figure is made" style="$PANELS$; flex: none; width: 340px; align-self: flex-start">
<div style="padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">How this figure is made</h2></div>
<div style="padding: 4px 14px 12px"><sc-for list="{{ notes }}" as="n" hint-placeholder-count="3"><div style="padding: 8px 0; border-bottom: 1px solid #EEF1F4"><div style="font-weight: 600">{{ n.t }}</div><div style="color: $T2$; line-height: 19px">{{ n.d }}</div></div></sc-for>
<div style="display: flex; gap: 8px; margin-top: 12px"><a href="{{ linkHref }}" style="$B2$">{{ linkLabel }}</a></div></div>
</aside>
</div>
</div>''',HEAD=pagehead('Reports','The schedules behind the year-end totals. Each row is a record you can trace to its document.'),INC=tabpane('income',inc),MIL=tabpane('mileage',mil),CON=tabpane('contractors',con),DON=tabpane('donations',don))
script=JSFM+'''
class Component extends DCLogic {
  constructor(p){ super(p); this.state={tab:'income',w9:false}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var T={income:['Income','@INC@','Income received in 2025','16 deposits. Total is the sum of these rows.'],mileage:['Mileage','@MI@ miles','Business mileage in 2025','@TR@ trips. Computed from filed purchases.'],contractors:['Contractors','$1,740.00','Contractor payments in 2025','Payments filed under Contractors, by person.'],donations:['Donations','$425.00','Donation receipts in 2025','3 receipts. Personal, listed for your accountant.']};
    var N={income:[{t:'Sum of deposits',d:'Each row is a deposit read from a statement. Nothing is typed in by hand.'},{t:'Checked against the 1099-K',d:'StayFinder reports $46,230.00 in 12 payments. The register holds 12 StayFinder payouts totalling $46,230.00. They match.'},{t:'Not on any tax form',d:'4 guest parking fees received by Venmo, $100.00.'}],
      mileage:[{t:'One trip per store per day',d:'A day with at least one filed business purchase at a store counts as one round trip, however many purchases were made.'},{t:'Distances are yours',d:'Round-trip miles from the rental to each store were entered by you.'},{t:'Not counted yet',d:'Millbrook Hardware, 7 purchases in Needs review, 9.4 miles each. They count once filed as business.'},{t:'Refunds',d:'A refund is not a trip. The Northgate Hardware refund on Apr 19 adds no miles.'}],
      contractors:[{t:'Who is listed',d:'Anyone paid under the Contractors category in 2025, with the total of their filed payments.'},{t:'W-9 status',d:s.w9?'Both contractors have a W-9 on file.':'T. Marsh has no W-9 on file. Ask for one and add it in Documents.'},{t:'Kept private',d:'W-9s hold tax numbers. They are left out of a Google Drive copy unless you include them.'}],
      donations:[{t:'Receipts only',d:'Each row is a receipt you added. A donation is listed here and never counted as a business expense.'}]};
    var L={income:['Transactions.dc.html','Open Transactions'],mileage:['Review.dc.html','Open Needs review'],contractors:['Documents.dc.html','Open Documents'],donations:['Documents.dc.html','Open Documents']};
    var show={}, tabs=Object.keys(T).map(function(k){ var on=s.tab===k; show[k]=on?'block':'none'; return {label:T[k][0],fig:T[k][1],on:on?'true':'false',bg:on?'#FFFFFF':'transparent',fw:on?700:500,bd:on?'#B9C2CE':'transparent',bb:on?'#FFFFFF':'#B9C2CE',pick:function(){ set({tab:k}); }}; });
    var people=[{name:'J. Rowe',work:'Cleaning',via:'Venmo',n:6,amt:'$1,080.00',w9:'On file',tc:'#1D6843',tb:'#E4F1EA',actLabel:'View W-9',act:function(){}},
      {name:'T. Marsh',work:'Snow removal',via:'PayPal',n:3,amt:'$660.00',w9:s.w9?'On file':'Missing',tc:s.w9?'#1D6843':'#8A4F00',tb:s.w9?'#E4F1EA':'#FBEFD9',actLabel:s.w9?'Undo':'Mark received',act:function(){ set({w9:!s.w9}); }}];
    return { tabs:tabs,show:show,title:T[s.tab][2],sub:T[s.tab][3],notes:N[s.tab],linkHref:L[s.tab][0],linkLabel:L[s.tab][1],people:people };
  }
}'''
script=script.replace('@INC@',fm(S['inc'])).replace('@MI@',f"{S['miles']:.1f}").replace('@TR@',str(S['trips']))
write('Reports.dc.html',doc('Reports','reports',content,script))
print(tr)
