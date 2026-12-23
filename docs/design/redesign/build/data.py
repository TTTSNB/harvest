# Invented data for the HARVEST redesign. All amounts in cents.
M='Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split()
ACC=['Checking 4410','Business card 7723','Store card 1180','PayPal','Venmo']
MISSING={(1,7),(2,10)}; BAD={(2,2)}; NOACT={(4,2)}
CATS=['Guest experience','Utilities','Professional services','Technology and office','Facility','Furnishings','Transport','Insurance','Contractors','Rent']
seed=7
def rnd():
    global seed
    seed=(seed*16807)%2147483647
    return seed/2147483647
T=[]
def add(m,d,who,a,acc,cat=None,by=None,**o):
    if (acc,m) in MISSING or (acc,m) in BAD: return
    t=dict(id=len(T)+1,m=m,d=d,who=who,a=int(round(a*100)),acc=acc,cat=cat,by=by,kind='expense',g=None,sug=None,why=None,holder=None,biz=None,note=None)
    t.update(o); T.append(t)
RULE='Rule'; YOU='You'
for i,a in enumerate([212.4,198.15,176.3,141.9,133.25,188.6,241.75,252.1,203.45,149.8,162.35,207.9]): add(i,6,'Lakeland Electric',a,0,'Utilities',RULE)
for i,a in enumerate([148.2,139.6,96.4,61.15,44.3,38.9,37.25,38.1,41.7,67.85,104.5,151.3]): add(i,14,'Prairie Gas',a,1,'Utilities',RULE)
for i,a in enumerate([2840,2615,3320,3780,4210,4655,5120,4980,4105,3890,3240,3475]): add(i,27,'StayFinder payout',a,0,'Rental income',RULE,kind='income')
for i in [1,4,5,8]: add(i,12,'Guest parking fee',25,4,'Rental income',YOU,kind='income')
for i in range(12):
    add(i,1,'Brightline Internet',84.99,1,'Utilities',RULE)
    add(i,22,'StreamBox',17.99,2,'Guest experience',RULE)
    add(i,3,'Alder Property LLC',1500,0,g='Alder Property LLC',why='related')
    add(i,17,'Tri-County Mobile',82,0,'Utilities',YOU,biz=4100,note='Phone is used about half for bookings and guests')
    if i%2: add(i,9,'J. Rowe',180,4,'Contractors',RULE)
for m,d,a in [(0,11,220),(1,8,220),(11,13,220)]: add(m,d,'T. Marsh',a,3,'Contractors',YOU)
for x in [(1,9,'Northgate Hardware',164.22,1,'Facility'),(3,18,'Northgate Hardware',88.4,1,'Facility'),(3,19,'Northgate Hardware',-21.5,1,'Facility'),(4,7,'Harbor Heating',640,0,'Facility'),(6,2,'Oak & Pine Home',389.5,1,'Furnishings'),(2,20,'Ledger & Lane CPA',725,0,'Professional services'),(5,3,'Hearth Mutual',1184,0,'Insurance')]:
    add(x[0],x[1],x[2],x[3],x[4],x[5],RULE if x[2]=='Hearth Mutual' else YOU)
def spread(n,a,f):
    for j in range(n):
        m=int((j+rnd())*12/n)%12; d=1+int(rnd()*27); v=a if n==1 else round(a*(.7+rnd()*.6),2)
        f(m,d,v)
for w,c,n,a in [('Fieldway Market','Guest experience',12,104),('Orchard Grocers','Guest experience',9,61)]:
    spread(n,a,lambda m,d,v:add(m,d,w,v,1,c,RULE))
quick=[('Linen Supply Co','Furnishings',4,138,11),('Millbrook Hardware','Facility',7,43,9),('Maple Laundry Service','Guest experience',7,58,14),('Welcome Basket Co','Guest experience',5,46,6),('CloudShelf Storage','Technology and office',1,119.88,1),('Quill Office Goods','Technology and office',5,32,4),('Hearthside Coffee Beans','Guest experience',6,24,8),('Kettle Appliance','Furnishings',2,89,2),('Green Acre Garden','Facility',4,37,5),('Sparrow Pest Control','Facility',3,85,4),('Soap & Sundry','Guest experience',6,28,7),('Lockwise Keys','Facility',2,46,3),('SignPost Ads','Professional services',3,40,3),('City Parking','Transport',5,12,6),('Paper Lantern Cards','Guest experience',3,14,2),('TuneCast Music','Guest experience',12,10.99,12),('Doorbell Watch','Technology and office',1,99.99,1),('Junction Hauling','Facility',1,210,2),('Bright Bulb Outlet','Facility',3,21,4),('Post Office','Technology and office',4,11,5)]
for w,c,n,a,h in quick:
    spread(n,a,lambda m,d,v:add(m,d,w,v,3 if w in('CloudShelf Storage','TuneCast Music','Doorbell Watch') else 1,g=w,sug=c,why='history',hist=h))
single=[('Bigbox Warehouse',8,132,'mixed'),('Copper Pan Kitchen',2,74,'new'),('Redbird Fuel',9,38,'fuel'),('Circuit Barn',1,612,'new'),('Lumen Lighting',1,164,'new'),('Tidewater Tickets',2,58,'personal'),('Marigold Florist',2,36,'new'),('Union Bike Shop',1,92,'personal'),('Page & Spine Books',3,19,'new'),('Juniper Pharmacy',4,17,'personal'),('Stonebridge Tile',1,248,'new'),('Willow Paint',2,67,'new'),('Corner Slice Pizza',6,23,'personal'),('Atlas Rental Tools',1,85,'new'),('Northline Shoes',1,110,'personal'),('Hobby Harbor',2,31,'personal'),('Silver Screen Cinema',2,28,'personal'),('Peak Outdoor',1,76,'new'),('Blue Door Thrift',2,22,'new')]
for w,n,a,why in single:
    spread(n,a,lambda m,d,v:add(m,d,w,v,2,g=w,why=why))
for m,d,a in [(2,11,186.4),(5,8,143.15),(9,17,221.9)]: add(m,d,'Homestead Depot',a,1,g='Homestead Depot (R. Vale)',why='holder',holder='R. Vale')
for m,d,a,item in [(3,4,64.2,'towels'),(5,12,38.75,'printer ink'),(7,23,129,'bedside lamps'),(9,28,22.4,'phone case')]: add(m,d,'Marketplace',a,2,g='Marketplace',why='orders',item=item)
add(8,24,'Check 1088',450,0,g='Check 1088',why='check')
add(6,19,'Corner Garden Supply',47.6,5,g='Corner Garden Supply',why='receipt')
ACC.append('Receipt, no statement')
# transfers: checking pays the business card balance of the previous month on the 28th
card=lambda m: sum(t['a'] for t in T if t['acc']==1 and t['m']==m)
for m in range(1,12):
    amt = 61840 if m==8 else card(m-1)   # Aug statement missing: amount known only from checking
    T.append(dict(id=len(T)+1,m=m,d=28,who='Payment to Business card 7723',a=amt,acc=0,cat='Transfer between own accounts',by=RULE,kind='transfer',g=None,sug=None,why=None,holder=None,biz=None,note=None))
T.sort(key=lambda t:(t['m'],t['d'],t['id']))
for i,t in enumerate(T): t['id']=i+1
def counted(t):
    if t['kind']!='expense' or not t['cat'] or t['cat']=='Personal': return 0
    return t['biz'] if t['biz'] is not None else t['a']
def fm(c,sign=False):
    s='-' if c<0 else ''
    return f"{s}${abs(c)/100:,.2f}"
def date(t): return f"{M[t['m']]} {t['d']}"
if __name__=='__main__':
    ex=[t for t in T if t['kind']=='expense']; filed=[t for t in ex if t['cat']]; q=[t for t in ex if not t['cat']]
    print('n all',len(T),'expense',len(ex),'filed',len(filed),'queue',len(q))
    print('income',fm(sum(t['a'] for t in T if t['kind']=='income')))
    print('filed counted',fm(sum(map(counted,filed))),'queue',fm(sum(t['a'] for t in q)))
    for c in CATS: print(c,fm(sum(counted(t) for t in filed if t['cat']==c)),len([t for t in filed if t['cat']==c]))
    from collections import OrderedDict
    g={}
    for t in q: g.setdefault(t['g'],[]).append(t)
    print(len(g),'groups'); 
    for k,L in sorted(g.items(),key=lambda x:-sum(t['a'] for t in x[1])): print(' ',k,len(L),fm(sum(t['a'] for t in L)),L[0]['sug'],L[0]['why'])
    print('sug groups',len([k for k,L in g.items() if L[0]['sug']]),'tx',sum(len(L) for L in g.values() if L[0]['sug']),fm(sum(t['a'] for L in g.values() if L[0]['sug'] for t in L)))
    for by in('Rule','You'): print(by,len([t for t in T if t['by']==by]))
    print('dec card',[(date(t),t['who'],fm(t['a'])) for t in T if t['acc']==1 and t['m']==11])
    for a in range(6): print(ACC[a],[len([t for t in T if t['acc']==a and t['m']==m]) for m in range(12)])
EX=[t for t in T if t['kind']=='expense']; FILED=[t for t in EX if t['cat']]; Q=[t for t in EX if not t['cat']]
INC=[t for t in T if t['kind']=='income']; TR=[t for t in T if t['kind']=='transfer']
S=dict(nex=len(EX),nfiled=len(FILED),nq=len(Q),inc=sum(t['a'] for t in INC),ninc=len(INC),filed=sum(map(counted,FILED)),q=sum(t['a'] for t in Q))
GROUPS={}
for t in Q: GROUPS.setdefault(t['g'],[]).append(t)
S['ng']=len(GROUPS); S['nsg']=len([1 for L in GROUPS.values() if L[0]['sug']]); S['nst']=sum(len(L) for L in GROUPS.values() if L[0]['sug']); S['sugamt']=sum(t['a'] for L in GROUPS.values() if L[0]['sug'] for t in L)
CAT={c:(len([t for t in FILED if t['cat']==c]),sum(counted(t) for t in FILED if t['cat']==c)) for c in CATS}
MILES={'Fieldway Market':3.2,'Northgate Hardware':11.8,'Millbrook Hardware':9.4,'Oak & Pine Home':18.4,'Orchard Grocers':2.6}
def trips():
    o={}
    for t in FILED:
        if t['who'] in MILES and t['a']>0: o.setdefault(t['who'],set()).add((t['m'],t['d']))
    return [(w,len(s),MILES[w],round(len(s)*MILES[w],1)) for w,s in o.items()]
S['miles']=round(sum(x[3] for x in trips()),1); S['trips']=sum(x[1] for x in trips())
S['pct']=int(100*sum(abs(t['a']) for t in FILED)/sum(abs(t['a']) for t in EX))
def cov(a,m):
    if (a,m) in MISSING: return 'missing'
    if (a,m) in BAD: return 'bad'
    if (a,m) in NOACT: return 'none'
    return 'ok'
