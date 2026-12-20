import math, itertools
HL=5.8*60  # minutes, fade half-life
def run(a,b,H,L0,T,first=1.0):
    L=L0; t=0; dt=0.1; out={}
    while t<T:
        F=(a+b*L)
        L+= (F*H/(H+L) - L*math.log(2)/HL)*dt; t+=dt
    return L
def when(a,b,H,marks,T=400):
    L=0;t=0;dt=0.1;res=[];ms=list(marks)
    while t<T and ms:
        L+=((a+b*L)*H/(H+L)-L*math.log(2)/HL)*dt;t+=dt
        if L>=ms[0]: res.append((ms.pop(0),round(t)))
    return res
best=None
for a in [x*2 for x in range(1,40)]:
    for b in [x*0.02 for x in range(0,60)]:
        e=(run(a,b,150,0,36)-570)**2+(run(a,b,150,250,36)-1075)**2+ (run(a,b,150,0,15)-200)**2*0.3
        if best is None or e<best[0]: best=(e,a,b)
e,a,b=best; print("fit a=%.1f b=%.2f err=%.0f"%(a,b,e), "check 0->%d, 250->%d in 36"%(run(a,b,150,0,36),run(a,b,150,250,36)))
print("now  H=150:",when(a,b,150,[50,120,250,500,900]))
for H in [20,25,30,35,40,50,60,75]:
    print("H=%d:"%H,when(a,b,H,[50,120,250,500,900]))
