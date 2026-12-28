# RETRO VOICEPRINT 36: the parts of the four boards with a circuit. What is wired to what must agree with data/connections.csv (netcheck.py compares).
# Places are millimetres on the board itself, seen from the side with the parts, y up (as in data/geometry.json). Nets that go from board to board through
# a cable get a letter for their board: plain = FRONT, _V = VOICE, _K = KEY (the lid), _B = BACK.
import sys, os, json, csv, math
H=os.path.dirname(os.path.abspath(__file__)); D=H+'/../../data/'
NAME='retro-voiceprint-36'; TITLE='RETRO VOICEPRINT 36'; DATE='2026-12-28'; REV='0.1'; L='VoiceParts'; LICENSE='MIT'
PANEL=json.load(open(D+'panel_A.json')); PW,PH=PANEL['size']; GEO=json.load(open(D+'geometry.json'))
OFF={k:(v['dx'],v['dy']) for k,v in PANEL['pieces'].items()}                 # front, voice, lid, back on the sheet, y up
R3='Resistor_SMD:R_0603_1608Metric'; C3='Capacitor_SMD:C_0603_1608Metric'; C8='Capacitor_SMD:C_0805_2012Metric'; S23='Package_TO_SOT_SMD:SOT-23'; S5='Package_TO_SOT_SMD:SOT-23-5'; S6='Package_TO_SOT_SMD:SOT-23-6'
RM={'330R':'RC0603FR-07330RL','4.7k':'RC0603FR-074K7L','5.1k':'RC0603FR-075K1L','10k':'RC0603FR-0710KL','47k':'RC0603FR-0747KL'}
CM={'100n':('C0603C104K4RACTU',C3),'1u':('CL10B105KA8NNNC',C3),'10u':('CC0805KRX5R6BB106',C8)}
PARTS=[]; _g=['','']; SUF={'front':'','voice':'_V','lid':'_K','back':'_B'}
def G(board,block,t): _g[:]=[board,block,t]
def add(ref,lib,sym,val,fp,pins,pos,rot=0,mpn='',side='F',nobom=False,kind=None):
    s=SUF[_g[0]]; P={str(k):(None if v is None else v+s) for k,v in pins.items()}
    PARTS.append(dict(ref=ref,lib=lib,sym=sym,value=val,fp=fp,pins=P,board=_g[0],block=_g[1],grp=_g[2],pos=pos,rot=rot,side=side,kind=kind or ref.rstrip('0123456789'),mpn=mpn,nobom=nobom or not mpn,note=''))
def R(ref,v,a,b,x,y,rot=0): add(ref,'Device','R',v,R3,{1:a,2:b},(x,y),rot,RM[v])
def C(ref,v,a,x,y,rot=0): add(ref,'Device','C',v,CM[v][1],{1:a,2:'GND'},(x,y),rot,CM[v][0])
HEADER=['5V','3V3','GND','LCD_BL','I2C_SCL','I2C_SDA','LCD_SCK','LCD_MOSI','LCD_CS','GND','LCD_DC','LCD_RST','LAMP_EN','GND']
CABLE=['5V','3V3','GND','USB_DP','USB_DM','GND','VOL','BIRTH_N']; FFC=['3V3','GND','I2C_SDA','I2C_SCL','KEY_INT_N','GND']
num=lambda l:{i+1:n for i,n in enumerate(l)}
# ==== FRONT ====
G('front','FRONT','ESP32-S3. GPIO 35-37 belong to the memory inside the module, GPIO 46 stays free. No radio is used')
GPIO={0:'BOOT_N',1:'LCD_RST',2:'LCD_DC',3:'LCD_CS',4:'MEM_CS_N',5:'MEM_CLK',6:'MEM_DI',7:'MEM_DO',8:'LID',9:'VOL',10:'BIRTH_N',11:None,12:'LAMP_EN',13:None,14:'AMP_EN',15:None,16:None,17:None,18:None,19:'USB_DM',20:'USB_DP',21:'I2S_DIN',
 35:None,36:None,37:None,38:'KEY_INT_N',39:'I2C_SCL',40:'I2C_SDA',41:'LCD_SCK',42:'LCD_MOSI',43:'UART_TX',44:'UART_RX',45:'LCD_BL',46:None,47:'I2S_BCLK',48:'I2S_LRCLK'}
S3PIN={4:4,5:5,6:6,7:7,8:15,9:16,10:17,11:18,12:8,13:19,14:20,15:3,16:46,17:9,18:10,19:11,20:12,21:13,22:14,23:21,24:47,25:48,26:45,27:0,28:35,29:36,30:37,31:38,32:39,33:40,34:41,35:42,36:44,37:43,38:2,39:1}
add('U1','RF_Module','ESP32-S3-WROOM-1','ESP32-S3-WROOM-1-N16R8',L+':ESP32-S3-WROOM-1_no_radio',{1:'GND',40:'GND',41:'GND',2:'3V3',3:'EN',**{p:GPIO[g] for p,g in S3PIN.items()}},(24.0,77.0),0,'ESP32-S3-WROOM-1-N16R8')
C('C4','10u','3V3',9.7,86.9,90); C('C5','100n','3V3',12.0,86.7,90); R('R1','10k','EN','3V3',12.0,83.6,90); C('C1','1u','EN',9.7,83.4,270)
G('front','FRONT','To write the program: hold BOOT to GND while USB is plugged in. EN to GND = start again')
add('TP1','Connector','TestPoint','BOOT',L+':Pad_2mm',{1:'BOOT_N'},(41.2,95.6),kind='TP'); add('TP2','Connector','TestPoint','GND',L+':Pad_2mm',{1:'GND'},(46.1,95.6),kind='TP'); add('TP3','Connector','TestPoint','EN',L+':Pad_2mm',{1:'EN'},(50.6,95.6),kind='TP')
for i,n in enumerate(('UART_TX','UART_RX','5V','3V3')): add('TP%d'%(4+i),'Connector','TestPoint',n,L+':Pad_1.4mm',{1:n},(41.0+3.5*i,98.7),kind='TP')
G('front','FRONT','Birth memory, 16 MB: the state of the machine at the moment of its first word')
add('U2','Memory_Flash','W25Q128JVS','W25Q128JVSIQ','Package_SO:SOIC-8_5.23x5.23mm_P1.27mm',{1:'MEM_CS_N',2:'MEM_DO',3:'MEM_WP_N',4:'GND',5:'MEM_DI',6:'MEM_CLK',7:'MEM_HOLD_N',8:'3V3'},(7.6,76.5),0,'W25Q128JVSIQ')
C('C6','100n','3V3',7.6,71.6,0); R('R2','10k','MEM_CS_N','3V3',7.6,69.8,0); R('R3','10k','MEM_WP_N','3V3',7.6,68.0,0); R('R4','10k','MEM_HOLD_N','3V3',7.3,81.2,0)
G('front','FRONT','Pull-ups and pull-downs. Screen light, lamps and amplifier stay off while the chip starts')
R('R5','4.7k','I2C_SDA','3V3',7.6,66.2,0); R('R6','4.7k','I2C_SCL','3V3',7.6,64.4,0); R('R7','10k','KEY_INT_N','3V3',7.6,62.6,0); R('R8','10k','BIRTH_N','3V3',7.6,60.8,0)
R('R9','10k','LCD_BL','GND',7.6,59.0,180); R('R10','10k','AMP_EN','GND',7.6,57.2,180); R('R11','10k','LAMP_EN','GND',7.6,55.4,180)
G('front','FRONT','Class D amplifier. GAIN to 5 V = 6 dB, the smallest. SD_MODE low = off')
add('U3','Audio','MAX98357A','MAX98357AETE+T','Package_DFN_QFN:TQFN-16-1EP_3x3mm_P0.5mm_EP1.23x1.23mm',{1:'I2S_DIN',2:'5V',3:'GND',4:'AMP_EN',7:'5V',8:'5V',9:'SPK_P',10:'SPK_N',11:'GND',14:'I2S_LRCLK',15:'GND',16:'I2S_BCLK',17:'GND',5:None,6:None,12:None,13:None},(57.0,56.0),0,'MAX98357AETE+T')
C('C2','10u','5V',52.2,56.8,90); C('C3','100n','5V',54.0,57.6,90)
add('LS1','Device','Speaker','8R 2W, on wires',L+':Speaker_Pads',{1:'SPK_P',2:'SPK_N'},(64.4,57.0),0,kind='LS')
G('front','FRONT','The lid: a magnet in it closes this switch (low = closed)')
add('U4','Sensor_Magnetic','AH1806-W','AH1912-W-7',S23,{1:'3V3',2:'LID',3:'GND'},(64.0,95.5),0,'AH1912-W-7'); C('C7','100n','3V3',67.6,95.5,90)
G('front','FRONT','To the keys in the lid (flat cable), to the lamps and the screen (14 pins), to the back board (8 wires)')
add('J1','Connector_Generic_MountingPin','Conn_01x06_MountingPin','FFC 6, 1 mm, contacts below',L+':Wuerth_68610614422_1x06_P1.0mm',{**num(FFC),'MP':'GND'},(0.0,5.0),0,'68610614422',kind='FPC')     # mouth down
add('J5','Connector_Generic','Conn_01x14','14 pins to VOICE',L+':PinHeader_1x14_P2.54mm',num(HEADER),(34.0+2.54*6.5,45.6),0,kind='JH')
add('J7','Connector_Generic','Conn_01x08','8 wires to BACK',L+':Wires_1x08_P2.54mm',num(CABLE),(72.7,58.3),270,kind='JW')
# ==== VOICE ====
G('voice','VOICE','From the 14 pins of FRONT')
add('J6','Connector_Generic','Conn_01x14','14 pins to FRONT',L+':PinHeader_1x14_P2.54mm',num(HEADER),(34.0+2.54*6.5,45.6),0,kind='JH')
G('voice','VOICE','Display NHD-2.8-240320AF-CSXP-F. Its film comes from the left with contact 1 below: contact n of the connector is 41-n of the display. IM2-0 = 110 (4-wire SPI)')
lcd={1:'GND',2:None,3:None,4:None,5:None,6:None,7:'3V3',8:'3V3',9:'LCD_MOSI',10:'LCD_CS',11:'LCD_SCK',12:'LCD_DC',13:'GND',**{p:'GND' for p in range(14,30)},30:'LCD_RST',31:'GND',32:'3V3',33:'3V3',**{p:'BL_K' for p in range(34,38)},38:'BL_A',39:'GND',40:None}
add('J2','Connector_Generic_MountingPin','Conn_01x40_MountingPin','Display, contacts 40..1','Connector_FFC-FPC:Omron_XF2M-4015-1A_1x40-1MP_P0.5mm_Horizontal',{**{41-p:n for p,n in lcd.items()},'MP':'GND'},(30.0,74.5),270,'XF2M-4015-1A',kind='FPC')
C('C23','100n','3V3',19.4,86.4,0); C('C24','10u','3V3',19.6,88.8,0)
G('voice','VOICE','Light of the screen: three resistors hold it below 20 mA, whatever the program does. Off while the chip starts (R9 on FRONT)')
R('R20','330R','5V','BL_A',19.4,79.0,0); R('R21','330R','5V','BL_A',19.4,77.2,0); R('R22','330R','5V','BL_A',19.4,75.4,0); add('Q1','Transistor_FET','AO3400A','AO3400A',S23,{1:'LCD_BL',2:'GND',3:'BL_K'},(19.6,71.4),0,'AO3400A')
G('voice','VOICE','Lamp driver, I2C address 0x74. R23 = 47k: 1.4 mA for each lamp at most, 14 times less than its rating. SDB low = all off')
CA=[21,22,23,24,25,26,27,28,1]; CB=[7,8,9,10,11,12,13,14,15]
add('U5','Driver_LED','IS31FL3731-QF','IS31FL3731-QFLS2-TR','Package_DFN_QFN:QFN-28-1EP_4x4mm_P0.4mm_EP2.3x2.3mm',{2:'3V3',3:'LAMP_EN',4:None,5:'GND',6:'LAMP_R',16:'LAMP_C',17:'GND',18:'GND',19:'I2C_SDA',20:'I2C_SCL',29:'GND',**{p:'LAMP_A%d'%(i+1) for i,p in enumerate(CA)},**{p:'LAMP_B%d'%(i+1) for i,p in enumerate(CB)}},(22.0,54.0),90,'IS31FL3731-QFLS2-TR')
C('C22','100n','3V3',20.6,49.4,0); C('C21','1u','3V3',20.6,47.6,0); R('R23','47k','LAMP_R','GND',24.4,49.4,0); C('C20','100n','LAMP_C',22.0,58.6,0)
G('voice','VOICE','The 144 lamps of the 36 bars. Every lamp sits between two of the 18 lines (data/lamps.csv)')
import lamps_draw as LD
for l,(i,j,x,z) in enumerate(LD.LAMP):
    m,c,a=LD.S[l]; up=LD.TURN[l] if l in LD.TURN else LD.LZ[m,c]>LD.LZ[m,a]          # pad 1 = cathode. Turned 90: pad 1 is below; turned 270: above
    add('D%d'%(l+1),'Device','LED','amber','LED_SMD:LED_0603_1608Metric',{1:LD.net(m,c),2:LD.net(m,a)},(x,round(z,3)),270 if up else 90,'150060AS75000')
# ==== KEY, the lid ====
G('lid','KEY','From FRONT through the flat cable')
add('J3','Connector_Generic_MountingPin','Conn_01x06_MountingPin','FFC 6, 1 mm, contacts below',L+':Wuerth_68610614422_1x06_P1.0mm',{**num(FFC[::-1]),'MP':'GND'},(0.0,78.6),180,'68610614422',kind='FPC')     # mouth towards the hinge; way 1 here is way 6 on FRONT
KEYS=list(csv.DictReader(open(D+'keys.csv'))); PIN16=[4,5,6,7,8,9,10,11,13,14,15,16,17,18,19,20]
SPOT={p['name'][3:]:(p['u'],p['v']) for p in []}
nm=lambda k:'KEY_'+k.replace(',','COMMA').replace('.','DOT')
for u,ad,x in(('U6','0x20',-34.0),('U7','0x21',34.0)):
    G('lid','KEY','Key reader %s. Inputs with pull-ups of 100k inside; any change pulls KEY_INT_N low'%ad)
    P={PIN16[int(k['port'])*8+int(k['bit'])]:nm(k['key']) for k in KEYS if k['tca9555']==ad}
    add(u,'Interface_Expansion','TCA9555PWR','TCA9555PWR','Package_SO:TSSOP-24_4.4x7.8mm_P0.65mm',{1:'KEY_INT_N',21:'3V3' if ad=='0x21' else 'GND',2:'GND',3:'GND',12:'GND',24:'3V3',22:'I2C_SCL',23:'I2C_SDA',**P},(x,85.5),90,'TCA9555PWR')
    C('C8' if u=='U6' else 'C9','100n','3V3',x-6.4,85.5,90)
G('lid','KEY','32 keys, 34 switches: HELLO and SPACE have two each. Pressed = low')
n=0
for k in KEYS:
    sw=[(float(k['u_mm']),float(k['v_mm']))]
    if k['key'] in('HELLO','SPACE'): sw={'HELLO':[(-49.6,30.2),(-24.8,30.2)],'SPACE':[(7.44,30.2),(42.16,30.2)]}[k['key']]
    k['sw']=sw
SWS=[(k['key'],x,y) for k in sorted(KEYS,key=lambda k:(-float(k['v_mm']),float(k['u_mm']))) for x,y in k['sw']]
for i,(k,x,y) in enumerate(SWS): add('SW%d'%(i+1),'Switch','SW_Push',k,L+':SW_Wuerth_430182050816',{1:nm(k),2:'GND'},(x,y),0,'430182050816',kind='SW')
# ==== BACK ====
G('back','BACK','USB-C input, 5 V: fuse, protection against static and too much voltage')
add('J4','Connector','USB_C_Receptacle_USB2.0_16P','USB-C, upright',L+':USB_C_GCT_USB4120-03-C',{**{a:'GND' for a in('A1','A12','B1','B12','S1')},**{a:'VBUS' for a in('A4','A9','B4','B9')},'A5':'CC1','B5':'CC2','A6':'USB_DP_J','B6':'USB_DP_J','A7':'USB_DM_J','B7':'USB_DM_J','A8':None,'B8':None},(-44.0,36.0),0,'USB4120-03-C',kind='USB')
R('R30','5.1k','CC1','GND',-36.6,40.4,0); R('R31','5.1k','CC2','GND',-36.6,31.6,0)
add('U9','Power_Protection','USBLC6-2SC6','USBLC6-2SC6',S6,{1:'USB_DP_J',6:'USB_DP',3:'USB_DM_J',4:'USB_DM',2:'GND',5:'5V'},(-44.0,48.0),90,'USBLC6-2SC6')
add('F1','Device','Polyfuse','PTC 1.1A 16V','Fuse:Fuse_1812_4532Metric',{1:'VBUS',2:'5V'},(-56.4,45.0),90,'MF-MSMF110/16X-2'); add('D145','Diode','SMF5V0A','SMF5.0A','Diode_SMD:D_SMF',{1:'5V',2:'GND'},(-62.4,45.0),270,'SMF5.0A')
G('back','BACK','3.3 V for all boards')
add('U8','Regulator_Linear','AP2112K-3.3','AP2112K-3.3',S5,{1:'5V',2:'GND',3:'5V',4:None,5:'3V3'},(-45.6,58.4),0,'AP2112K-3.3TRG1'); C('C30','1u','5V',-50.2,58.4,90); C('C31','10u','3V3',-41.4,58.4,90)
G('back','BACK','Volume, and the button that starts the birth again (hold for 3 seconds)')
add('RV1','Device','R_Potentiometer','VOLUME 10k',L+':Bourns_PTV09A-4',{1:'GND',2:'VOL',3:'3V3'},(-20.0-2.5,36.0+7.0),270,'PTV09A-4015F-B103',kind='RV')
add('SW35','Switch','SW_Push','BIRTH','Button_Switch_SMD:SW_SPST_TL3342',{1:'BIRTH_N',2:'GND'},(4.0,36.0),0,'TL3342F160QG',kind='TACT')
G('back','BACK','To FRONT: 8 wires, 90 mm')
add('J8','Connector_Generic','Conn_01x08','8 wires to FRONT',L+':Wires_1x08_P2.54mm',num(CABLE),(-31.0+2.54*3.5,62.2),0,kind='JW')
UNIT={'FRONT':('Front','front'),'VOICE':('Voice','voice'),'KEY':('Keys','keys'),'BACK':('Back','back')}
PWR_FLAGS=['GND','5V','3V3','GND_V','5V_V','3V3_V','GND_K','3V3_K','GND_B','VBUS_B','5V_B']
SRC_SYM=sorted({(p['lib'],p['sym']) for p in PARTS}); SRC_FP=sorted({p['fp'] for p in PARTS}); BLOCKS=[]
for p in PARTS:
    p['lib']=L; p['fp']=L+':'+p['fp'].split(':')[1]
    if p['grp'] not in [b[1] for b in BLOCKS]: BLOCKS.append((p['block'],p['grp']))
if __name__=='__main__':
    import collections; print(len(PARTS),'parts',sum(not p['nobom'] for p in PARTS),'to solder',collections.Counter(p['board'] for p in PARTS),len(SRC_SYM),'symbols',len(SRC_FP),'footprints',len({n for p in PARTS for n in p['pins'].values() if n}),'nets')
