/* ---------- 在线更新 (WinINet动态加载, 老系统失败静默) ---------- */
#define CUR_VER "1.0.1"
static char updVer[32]="",updUrl[512]="",updSha[80]="",updLog[512]="";
static int updAvail=0,updManual=0,updChecking=0;
static HWND hUpdLink=0;
typedef void*HINTERNET;
typedef HINTERNET(WINAPI*PFN_IOpen)(LPCSTR,DWORD,LPCSTR,LPCSTR,DWORD);
typedef HINTERNET(WINAPI*PFN_IOpenUrl)(HINTERNET,LPCSTR,LPCSTR,DWORD,DWORD,DWORD_PTR);
typedef BOOL(WINAPI*PFN_IRead)(HINTERNET,LPVOID,DWORD,LPDWORD);
typedef BOOL(WINAPI*PFN_IClose)(HINTERNET);
typedef BOOL(WINAPI*PFN_ISetOpt)(HINTERNET,DWORD,LPVOID,DWORD);
typedef BOOL(WINAPI*PFN_IQuery)(HINTERNET,DWORD,LPVOID,LPDWORD,LPDWORD);
static PFN_IOpen pIOpen;static PFN_IOpenUrl pIOpenUrl;static PFN_IRead pIRead;
static PFN_IClose pIClose;static PFN_ISetOpt pISetOpt;static PFN_IQuery pIQuery;
static int httpSaw404=0;
static int loadWinInet(void){
  if(pIOpen)return 1;
  HMODULE m=LoadLibraryA("wininet.dll");if(!m)return 0;
  pIOpen=(PFN_IOpen)GetProcAddress(m,"InternetOpenA");
  pIOpenUrl=(PFN_IOpenUrl)GetProcAddress(m,"InternetOpenUrlA");
  pIRead=(PFN_IRead)GetProcAddress(m,"InternetReadFile");
  pIClose=(PFN_IClose)GetProcAddress(m,"InternetCloseHandle");
  pISetOpt=(PFN_ISetOpt)GetProcAddress(m,"InternetSetOptionA");
  pIQuery=(PFN_IQuery)GetProcAddress(m,"HttpQueryInfoA");
  return pIOpen&&pIOpenUrl&&pIRead&&pIClose;
}
/* 下载URL到内存(上限maxLen)或文件(path非空), 三镜像+直连轮换 */
static const char*mirrors[4]={"https://gh-proxy.com/","https://ghfast.top/","https://ghproxy.net/",""};
static int httpGet(const char*url,char*buf,int maxLen,const char*savePath){
  httpSaw404=0;
  if(!loadWinInet())return 0;
  for(int mi=0;mi<4;mi++){
    char full[900];scpy(full,mirrors[mi]);scat(full,url);
    HINTERNET h=pIOpen("DjDriver",1,0,0,0); /*INTERNET_OPEN_TYPE_PRECONFIG*/
    if(!h)continue;
    if(pISetOpt){DWORD to=6000;pISetOpt(h,2,&to,4);pISetOpt(h,5,&to,4);pISetOpt(h,6,&to,4);}
    HINTERNET u=pIOpenUrl(h,full,0,0,0x84000000,0); /*RELOAD|NO_CACHE_WRITE*/
    if(!u){pIClose(h);continue;}
    if(pIQuery){DWORD status=0,len=4;
      if(pIQuery(u,19|0x20000000,&status,&len,0)){
        if(status==404)httpSaw404=1;
        if(status>=400){pIClose(u);pIClose(h);continue;}
      }}
    int total=0,ok=1;
    HANDLE fh=INVALID_HANDLE_VALUE;
    if(savePath){fh=CreateFileA(savePath,GENERIC_WRITE,0,0,CREATE_ALWAYS,0,0);if(fh==INVALID_HANDLE_VALUE)ok=0;}
    static char chunk[16384];
    while(ok){
      DWORD rd=0;
      if(!pIRead(u,chunk,sizeof(chunk),&rd)){ok=0;break;}
      if(rd==0)break;
      if(savePath){DWORD w;if(!WriteFile(fh,chunk,rd,&w,0)||w!=rd)ok=0;}
      else{
        if(total+(int)rd>=maxLen){ok=0;break;}
        memcpy(buf+total,chunk,rd);
      }
      total+=(int)rd;
      if(total>64*1024*1024){ok=0;break;}
    }
    if(fh!=INVALID_HANDLE_VALUE)CloseHandle(fh);
    pIClose(u);pIClose(h);
    if(ok&&total>0){if(buf)buf[total]=0;return total;}
  }
  return 0;
}
static int verCmp(const char*a,const char*b){
  while(*a||*b){
    int x=0,y=0;
    while(*a>='0'&&*a<='9')x=x*10+(*a++-'0');
    while(*b>='0'&&*b<='9')y=y*10+(*b++-'0');
    if(x!=y)return x>y?1:-1;
    if(*a=='.')a++;if(*b=='.')b++;
  }
  return 0;
}
static void parseVerFile(char*buf){
  /* 行1版本 行2下载地址 行3sha256 行4起更新内容 */
  char*lines[4]={0,0,0,0};int li=0;char*p=buf;lines[0]=p;
  while(*p&&li<3){if(*p=='\n'){*p=0;lines[++li]=p+1;}p++;}
  for(int i=0;i<4;i++)if(lines[i])trim(lines[i]);
  if(lines[0])scpyn(updVer,lines[0],32);
  if(lines[1])scpyn(updUrl,lines[1],512);
  if(lines[2])scpyn(updSha,lines[2],80);
  if(lines[3])scpyn(updLog,lines[3],512);
}
/* SHA256 */
typedef struct{unsigned s[8];unsigned long long len;unsigned char buf[64];int buflen;}Sha256;
static const unsigned K256[64]={0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2};
#define ROR(x,n)(((x)>>(n))|((x)<<(32-(n))))
static void shaBlock(Sha256*c,const unsigned char*p){
  unsigned w[64];
  for(int i=0;i<16;i++)w[i]=(p[i*4]<<24)|(p[i*4+1]<<16)|(p[i*4+2]<<8)|p[i*4+3];
  for(int i=16;i<64;i++){unsigned s0=ROR(w[i-15],7)^ROR(w[i-15],18)^(w[i-15]>>3);unsigned s1=ROR(w[i-2],17)^ROR(w[i-2],19)^(w[i-2]>>10);w[i]=w[i-16]+s0+w[i-7]+s1;}
  unsigned a=c->s[0],b=c->s[1],cc=c->s[2],d=c->s[3],e=c->s[4],f=c->s[5],g=c->s[6],h=c->s[7];
  for(int i=0;i<64;i++){
    unsigned S1=ROR(e,6)^ROR(e,11)^ROR(e,25);unsigned ch=(e&f)^(~e&g);
    unsigned t1=h+S1+ch+K256[i]+w[i];
    unsigned S0=ROR(a,2)^ROR(a,13)^ROR(a,22);unsigned mj=(a&b)^(a&cc)^(b&cc);
    unsigned t2=S0+mj;
    h=g;g=f;f=e;e=d+t1;d=cc;cc=b;b=a;a=t1+t2;
  }
  c->s[0]+=a;c->s[1]+=b;c->s[2]+=cc;c->s[3]+=d;c->s[4]+=e;c->s[5]+=f;c->s[6]+=g;c->s[7]+=h;
}
static int sha256File(const char*path,char*hexOut){
  HANDLE h=CreateFileA(path,GENERIC_READ,FILE_SHARE_READ,0,OPEN_EXISTING,0,0);
  if(h==INVALID_HANDLE_VALUE)return 0;
  Sha256 c;unsigned init[8]={0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19};
  memcpy(c.s,init,32);c.len=0;c.buflen=0;
  static unsigned char buf[65536];DWORD rd;
  while(ReadFile(h,buf,sizeof(buf),&rd,0)&&rd>0){
    c.len+=rd;DWORD off=0;
    if(c.buflen){int need=64-c.buflen;if((int)rd<need)need=rd;memcpy(c.buf+c.buflen,buf,need);c.buflen+=need;off+=need;if(c.buflen==64){shaBlock(&c,c.buf);c.buflen=0;}}
    while(off+64<=rd){shaBlock(&c,buf+off);off+=64;}
    if(off<rd){memcpy(c.buf,buf+off,rd-off);c.buflen=rd-off;}
  }
  CloseHandle(h);
  unsigned long long bits=c.len*8;
  c.buf[c.buflen++]=0x80;
  if(c.buflen>56){while(c.buflen<64)c.buf[c.buflen++]=0;shaBlock(&c,c.buf);c.buflen=0;}
  while(c.buflen<56)c.buf[c.buflen++]=0;
  for(int i=7;i>=0;i--)c.buf[c.buflen++]=(unsigned char)(bits>>(i*8));
  shaBlock(&c,c.buf);
  const char*hex="0123456789abcdef";int j=0;
  for(int i=0;i<8;i++)for(int k=28;k>=0;k-=4)hexOut[j++]=hex[(c.s[i]>>k)&15];
  hexOut[j]=0;return 1;
}
static DWORD WINAPI updThread(LPVOID param){
  int manual=(int)(INT_PTR)param;
  if(!manual)Sleep(3000); /*启动后延迟, 不拖慢启动*/
  static char buf[8192];
  int n=httpGet("https://raw.githubusercontent.com/djbadboy-56959566-qq-com/soft/main/djdriver/update/version-a.txt",buf,8192,0);
  if(n>0){
    parseVerFile(buf);
    int valid=updVer[0]>='0'&&updVer[0]<='9'&&scontainsi(updVer,".")
      &&sstartsi(updUrl,"https://github.com/")&&slen(updSha)==64;
    if(valid&&verCmp(updVer,CUR_VER)>0){updAvail=1;PostMessageA(hMain,WM_APP+2,1,updManual);return 0;}
    if(valid){PostMessageA(hMain,WM_APP+2,0,updManual);return 0;}
    PostMessageA(hMain,WM_APP+2,2,updManual);return 0; /*内容无效=未发布*/
  }
  PostMessageA(hMain,WM_APP+2,httpSaw404?2:-1,updManual);
  return 0;
}
static void checkUpdate(int manual){
  if(updChecking){ /* 已在查: 手动点击只升级为手动弹窗, 不开第二个线程防重入 */
    if(manual){updManual=1;setStatus("正在检查更新...");}
    return;
  }
  updChecking=1;
  updManual=manual;
  if(manual)setStatus("正在检查更新...");
  HANDLE t=CreateThread(0,0,updThread,(LPVOID)(INT_PTR)manual,0,0);
  if(t)CloseHandle(t);
}
static void doUpdate(void){
  char msg[1024];scpy(msg,"发现新版 ");scat(msg,updVer);
  scat(msg," (当前 ");scat(msg,CUR_VER);scat(msg,")");
  if(updLog[0]){scat(msg,"\r\n\r\n更新内容: ");scat(msg,updLog);}
  scat(msg,"\r\n\r\n立即更新吗? 更新后程序会自动重启。");
  if(MessageBoxA(hMain,msg,"在线更新",MB_YESNO|MB_ICONINFORMATION)!=IDYES)return;
  setStatus("正在下载新版...");UpdateWindow(hMain);
  char tmp[440];pathJoin(tmp,exeDir,"dj-driver-update.tmp.exe");
  int n=httpGet(updUrl,0,0,tmp);
  if(n<=0){MessageBoxA(hMain,"下载失败, 请检查网络后重试。","在线更新",MB_OK|MB_ICONWARNING);setStatus("更新下载失败");return;}
  char hex[80];
  if(updSha[0]&&sha256File(tmp,hex)&&scmpi(hex,updSha)){
    DeleteFileA(tmp);
    MessageBoxA(hMain,"下载文件校验失败(sha256不一致), 已放弃更新。","在线更新",MB_OK|MB_ICONWARNING);
    setStatus("更新校验失败");return;
  }
  char self[400];GetModuleFileNameA(0,self,400);
  char bat[440];pathJoin(bat,exeDir,"dj-driver-update.bat");
  char content[1400];
  scpy(content,"@echo off\r\n:wait\r\nping -n 2 127.0.0.1 >nul\r\ncopy /y \"");
  scat(content,tmp);scat(content,"\" \"");scat(content,self);
  scat(content,"\" >nul\r\nif errorlevel 1 goto wait\r\ndel \"");scat(content,tmp);
  scat(content,"\"\r\nstart \"\" \"");scat(content,self);
  scat(content,"\"\r\ndel \"%~f0\"\r\n");
  writeAll(bat,content);
  char cmd[600];scpy(cmd,"cmd /c \"");scat(cmd,bat);scat(cmd,"\"");
  STARTUPINFOA si;PROCESS_INFORMATION pi;memset(&si,0,sizeof(si));si.cb=sizeof(si);
  if(CreateProcessA(0,cmd,0,0,FALSE,CREATE_NO_WINDOW,0,0,&si,&pi)){
    CloseHandle(pi.hProcess);CloseHandle(pi.hThread);
    PostQuitMessage(0);
  }else MessageBoxA(hMain,"启动更新脚本失败。","在线更新",MB_OK|MB_ICONWARNING);
}
