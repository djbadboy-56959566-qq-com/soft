/* Dj驱动备份1.0.2 A版 32位全系版
   纯C / ANSI老接口 / 无运行库 / 单文件
   目标: Windows 95 - 11 (32位, 64位系统靠WOW64) */
#define WIN32_LEAN_AND_MEAN
#define _WIN32_IE 0x0400
#include <windows.h>
#include <commctrl.h>

/* ---------- 自带字符串函数(不用CRT) ---------- */
static int slen(const char*s){int n=0;while(s[n])n++;return n;}
static void scpy(char*d,const char*s){while((*d++=*s++));}
static void scat(char*d,const char*s){while(*d)d++;while((*d++=*s++));}
static void scpyn(char*d,const char*s,int max){int i=0;while(i<max-1&&s[i]){d[i]=s[i];i++;}d[i]=0;}
static char lowc(char c){return (c>='A'&&c<='Z')?c+32:c;}
static int scmpi(const char*a,const char*b){while(*a&&*b){if(lowc(*a)!=lowc(*b))return 1;a++;b++;}return *a||*b;}
static int scontainsi(const char*h,const char*n){int hl=slen(h),nl=slen(n),i,j;if(!nl)return 1;for(i=0;i+nl<=hl;i++){for(j=0;j<nl;j++)if(lowc(h[i+j])!=lowc(n[j]))break;if(j==nl)return 1;}return 0;}
static int sstartsi(const char*s,const char*p){while(*p){if(lowc(*s)!=lowc(*p))return 0;s++;p++;}return 1;}
static void itoa2(int v,char*out){char t[16];int i=0,j=0;if(v<0){out[j++]='-';v=-v;}if(!v)t[i++]='0';while(v){t[i++]='0'+v%10;v/=10;}while(i)out[j++]=t[--i];out[j]=0;}
static void scatint(char*d,int v){char t[16];itoa2(v,t);scat(d,t);}
static void trim(char*s){int n=slen(s),i=0;while(s[i]==' '||s[i]=='\t')i++;if(i){int j=0;while(s[i])s[j++]=s[i++];s[j]=0;n=j;}while(n>0&&(s[n-1]==' '||s[n-1]=='\t'||s[n-1]=='\r'||s[n-1]=='\n'))s[--n]=0;}
static const char* basename(const char*p){const char*b=p;while(*p){if(*p=='\\'||*p=='/')b=p+1;p++;}return b;}
void*memcpy(void*d,const void*s,unsigned n){char*dd=d;const char*ss=s;while(n--)*dd++=*ss++;return d;}
void*memset(void*d,int c,unsigned n){char*dd=d;while(n--)*dd++=(char)c;return d;}

/* ---------- 全局 ---------- */
#define MAXDEV 640
typedef struct{char type[48];char name[192];char inf[80];char provider[128];char dir[320];int checked;int third;int compat;}Dev;
static Dev devs[MAXDEV];static int ndev=0;
static HWND hMain,hList,hChkMs,hChkAll,hBtnBk,hBtnRs,hStatus,hInfo[4];
static int fillingList=0;
static HFONT hFont;static HINSTANCE hInst;
static int restoreMode=0;
static char exeDir[320],winDir[320],sysDir[320];
static int isWow64=0,nativeArch=0; /*0=x86 9=amd64 12=arm64*/
typedef BOOL(WINAPI*PFN_IsWow64)(HANDLE,PBOOL);
typedef BOOL(WINAPI*PFN_Wow64Dis)(PVOID*);
typedef BOOL(WINAPI*PFN_Wow64Rev)(PVOID);
static PFN_Wow64Dis pWow64Dis=0;static PFN_Wow64Rev pWow64Rev=0;

static void setStatus(const char*s){SetWindowTextA(hStatus,s);}
static void pathJoin(char*out,const char*a,const char*b){scpy(out,a);int n=slen(out);if(n&&out[n-1]!='\\')scat(out,"\\");scat(out,b);}
static int fileExists(const char*p){DWORD a=GetFileAttributesA(p);return a!=INVALID_FILE_ATTRIBUTES&&!(a&FILE_ATTRIBUTE_DIRECTORY);}
static int dirExists(const char*p){DWORD a=GetFileAttributesA(p);return a!=INVALID_FILE_ATTRIBUTES&&(a&FILE_ATTRIBUTE_DIRECTORY);}
static void ensureDir(const char*p){char t[400];scpyn(t,p,400);for(int i=3;t[i];i++){if(t[i]=='\\'){t[i]=0;CreateDirectoryA(t,0);t[i]='\\';}}CreateDirectoryA(t,0);}
static void sanitize(char*s){for(int i=0;s[i];i++){char c=s[i];if(c=='\\'||c=='/'||c==':'||c=='*'||c=='?'||c=='"'||c=='<'||c=='>'||c=='|')s[i]='_';}trim(s);if(!s[0])scpy(s,"driver");}

/* WOW64重定向开关(64位系统上读真正的System32) */
static PVOID wowOld=0;
static void wowOff(void){if(pWow64Dis)pWow64Dis(&wowOld);}
static void wowOn(void){if(pWow64Rev&&wowOld){pWow64Rev(wowOld);wowOld=0;}}

/* ---------- 文件读写 ---------- */
static char*readAll(const char*path,int*outLen){
  HANDLE h=CreateFileA(path,GENERIC_READ,FILE_SHARE_READ,0,OPEN_EXISTING,0,0);
  if(h==INVALID_HANDLE_VALUE)return 0;
  DWORD sz=GetFileSize(h,0);if(sz==INVALID_FILE_SIZE||sz>4*1024*1024){CloseHandle(h);return 0;}
  char*buf=(char*)VirtualAlloc(0,sz+2,MEM_COMMIT,PAGE_READWRITE);if(!buf){CloseHandle(h);return 0;}
  DWORD rd=0;ReadFile(h,buf,sz,&rd,0);CloseHandle(h);buf[rd]=0;buf[rd+1]=0;
  if(rd>=2&&(unsigned char)buf[0]==0xFF&&(unsigned char)buf[1]==0xFE){
    /* UTF-16LE INF: 取低字节转ANSI(键名均为ASCII,中文值可能乱码但不影响备份) */
    DWORD j=0;for(DWORD i=2;i+1<rd;i+=2){char c=buf[i];buf[j++]=c?c:'?';}
    buf[j]=0;rd=j;
  }
  if(outLen)*outLen=(int)rd;return buf;
}
static void writeAll(const char*path,const char*data){
  HANDLE h=CreateFileA(path,GENERIC_WRITE,0,0,CREATE_ALWAYS,0,0);if(h==INVALID_HANDLE_VALUE)return;
  DWORD w;WriteFile(h,data,slen(data),&w,0);CloseHandle(h);
}
static int copyStream(const char*src,const char*dst){
  HANDLE a=CreateFileA(src,GENERIC_READ,FILE_SHARE_READ,0,OPEN_EXISTING,0,0);
  if(a==INVALID_HANDLE_VALUE)return 0;
  HANDLE b=CreateFileA(dst,GENERIC_WRITE,0,0,CREATE_ALWAYS,0,0);
  if(b==INVALID_HANDLE_VALUE){CloseHandle(a);return 0;}
  static char buf[65536];DWORD r,w;int ok=1;
  while(ReadFile(a,buf,sizeof(buf),&r,0)&&r>0){if(!WriteFile(b,buf,r,&w,0)||w!=r){ok=0;break;}}
  CloseHandle(a);CloseHandle(b);return ok;
}
static int copyDirRec(const char*src,const char*dst,int depth,int*count){
  if(depth>4)return 0;ensureDir(dst);
  char pat[420];pathJoin(pat,src,"*.*");
  WIN32_FIND_DATAA fd;HANDLE h=FindFirstFileA(pat,&fd);if(h==INVALID_HANDLE_VALUE)return 0;
  int ok=1;
  do{
    if(!scmpi(fd.cFileName,".")||!scmpi(fd.cFileName,".."))continue;
    char s[420],d[420];pathJoin(s,src,fd.cFileName);pathJoin(d,dst,fd.cFileName);
    if(fd.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY){if(!copyDirRec(s,d,depth+1,count))ok=0;}
    else{if(copyStream(s,d))(*count)++;else ok=0;}
  }while(FindNextFileA(h,&fd));
  FindClose(h);return ok;
}

/* ---------- INF解析 ---------- */
/* 在[section]里找key=value, 返回1找到 */
static int infGet(const char*buf,const char*section,const char*key,char*out,int outMax){
  char curSec[96]="";const char*p=buf;
  while(*p){
    char line[1024];int i=0;while(*p&&*p!='\n'&&i<1023)line[i++]=*p++;if(*p=='\n')p++;line[i]=0;trim(line);
    if(line[0]==';'||!line[0])continue;
    if(line[0]=='['){char*e=line+1;while(*e&&*e!=']')e++;*e=0;scpyn(curSec,line+1,96);trim(curSec);continue;}
    if(scmpi(curSec,section))continue;
    char*eq=line;while(*eq&&*eq!='=')eq++;if(!*eq)continue;*eq=0;trim(line);
    /* key可能带装饰如 CatalogFile.NTamd64 */
    int match=!scmpi(line,key);
    if(!match&&sstartsi(line,key)&&line[slen(key)]=='.')match=1;
    if(match){char*v=eq+1;trim(v);
      /* 去掉行尾注释(引号外分号) */
      int inq=0;for(int j=0;v[j];j++){if(v[j]=='"')inq=!inq;if(v[j]==';'&&!inq){v[j]=0;break;}}trim(v);
      scpyn(out,v,outMax);return 1;}
  }
  return 0;
}
static void infResolve(const char*buf,char*val,int max){
  /* %var% -> [Strings] */
  if(val[0]!='%')return;
  char var[96];int i=1,j=0;while(val[i]&&val[i]!='%'&&j<95)var[j++]=val[i++];var[j]=0;
  char r[256];
  if(infGet(buf,"Strings",var,r,256)||infGet(buf,"Strings.0804",var,r,256)){
    trim(r);int n=slen(r);
    if(n>=2&&r[0]=='"'&&r[n-1]=='"'){r[n-1]=0;scpyn(val,r+1,max);}
    else scpyn(val,r,max);
  }
}
typedef struct{char provider[160];char date[64];char ver[96];char catalog[128];}InfInfo;
static int parseInfInfo(const char*infPath,InfInfo*info){
  info->provider[0]=info->date[0]=info->ver[0]=info->catalog[0]=0;
  int len;char*buf=readAll(infPath,&len);if(!buf)return 0;
  char v[512];
  if(infGet(buf,"Version","Provider",v,512)){infResolve(buf,v,512);scpyn(info->provider,v,160);}
  if(infGet(buf,"Version","CatalogFile",v,512)){infResolve(buf,v,512);scpyn(info->catalog,v,128);}
  if(infGet(buf,"Version","DriverVer",v,512)){
    infResolve(buf,v,512);
    char*comma=v;while(*comma&&*comma!=',')comma++;
    if(*comma){*comma=0;scpyn(info->date,v,64);trim(info->date);scpyn(info->ver,comma+1,96);trim(info->ver);}
    else scpyn(info->ver,v,96);
  }
  VirtualFree(buf,0,MEM_RELEASE);return 1;
}
/* 收集[SourceDisksFiles*]文件清单, 返回个数 */
static int infFileList(const char*buf,char files[][96],int maxF){
  int cnt=0;char curSec[96]="";const char*p=buf;
  while(*p&&cnt<maxF){
    char line[1024];int i=0;while(*p&&*p!='\n'&&i<1023)line[i++]=*p++;if(*p=='\n')p++;line[i]=0;trim(line);
    if(line[0]==';'||!line[0])continue;
    if(line[0]=='['){char*e=line+1;while(*e&&*e!=']')e++;*e=0;scpyn(curSec,line+1,96);trim(curSec);continue;}
    if(!sstartsi(curSec,"SourceDisksFiles"))continue;
    /* 装饰过滤: .amd64只在amd64, .x86只在x86 */
    if(scontainsi(curSec,".amd64")&&nativeArch!=9)continue;
    if(scontainsi(curSec,".x86")&&nativeArch!=0)continue;
    if(scontainsi(curSec,".arm64")&&nativeArch!=12)continue;
    char*eq=line;while(*eq&&*eq!='=')eq++;if(*eq)*eq=0;trim(line);
    if(!line[0])continue;
    const char*b=basename(line);
    int dup=0;for(int j=0;j<cnt;j++)if(!scmpi(files[j],b))dup=1;
    if(!dup)scpyn(files[cnt++],b,96);
  }
  return cnt;
}
static int infCompat(const char*infPath){
  int len;char*buf=readAll(infPath,&len);if(!buf)return 1;
  int amd=scontainsi(buf,"ntamd64");
  int x86=scontainsi(buf,"ntx86");
  int arm=scontainsi(buf,"ntarm64");
  VirtualFree(buf,0,MEM_RELEASE);
  if(amd&&!x86&&nativeArch!=9)return 0;
  if(x86&&!amd&&nativeArch==9)return 0;
  if(arm&&!amd&&!x86&&nativeArch!=12)return 0;
  return 1;
}

/* ---------- 枚举驱动 ---------- */
static const char*typeName(const char*cls){
  struct{const char*en;const char*cn;}map[]={
    {"Display","显示适配器"},{"Net","网络适配器"},{"MEDIA","声音设备"},
    {"System","系统设备"},{"USB","USB控制器"},{"SCSIAdapter","存储控制器"},
    {"hdc","存储控制器"},{"Printer","打印机"},{"Bluetooth","蓝牙"},
    {"HIDClass","人体学输入设备"},{"Keyboard","键盘"},{"Mouse","鼠标"},
    {"Monitor","监视器"},{"DiskDrive","磁盘驱动器"},{"CDROM","光驱"},
    {"Battery","电池"},{"Computer","计算机"},{"Processor","处理器"},
    {"Image","图像设备"},{"Ports","端口"},{"Modem","调制解调器"},
    {"SmartCardReader","智能卡读卡器"},{"Camera","摄像头"},{"Biometric","生物识别"},
    {"SoftwareDevice","软件设备"},{"NetService","网络服务"},{"NetClient","网络客户端"},
    {"NetTrans","网络协议"},{"Volume","卷"},{"WPD","便携设备"},{0,0}};
  for(int i=0;map[i].en;i++)if(!scmpi(cls,map[i].en))return map[i].cn;
  return cls[0]?cls:"其他设备";
}
static int isOemInf(const char*inf){
  const char*b=basename(inf);
  if(!sstartsi(b,"oem"))return 0;
  int i=3;if(b[i]<'0'||b[i]>'9')return 0;
  while(b[i]>='0'&&b[i]<='9')i++;
  return !scmpi(b+i,".inf");
}
static void regStr(HKEY k,const char*name,char*out,int max){
  out[0]=0;DWORD t,sz=max;
  if(RegQueryValueExA(k,name,0,&t,(BYTE*)out,&sz)==ERROR_SUCCESS){out[max-1]=0;}
  else out[0]=0;
}
static void scanDevices(void){
  ndev=0;
  DWORD sam=KEY_READ|(isWow64?0x0100:0); /*KEY_WOW64_64KEY*/
  HKEY hClass;
  if(RegOpenKeyExA(HKEY_LOCAL_MACHINE,"SYSTEM\\CurrentControlSet\\Control\\Class",0,sam,&hClass)!=ERROR_SUCCESS)return;
  char sub[128];DWORD idx=0,subLen;
  while(ndev<MAXDEV){
    subLen=128;
    if(RegEnumKeyExA(hClass,idx++,sub,&subLen,0,0,0,0)!=ERROR_SUCCESS)break;
    if(sub[0]!='{')continue;
    HKEY hCls;if(RegOpenKeyExA(hClass,sub,0,sam,&hCls)!=ERROR_SUCCESS)continue;
    char cls[64];regStr(hCls,"Class",cls,64);
    char inst[128];DWORD ii=0,instLen;
    while(ndev<MAXDEV){
      instLen=128;
      if(RegEnumKeyExA(hCls,ii++,inst,&instLen,0,0,0,0)!=ERROR_SUCCESS)break;
      HKEY hDev;if(RegOpenKeyExA(hCls,inst,0,sam,&hDev)!=ERROR_SUCCESS)continue;
      Dev*d=&devs[ndev];
      regStr(hDev,"DriverDesc",d->name,192);
      regStr(hDev,"ProviderName",d->provider,128);
      regStr(hDev,"InfPath",d->inf,80);
      RegCloseKey(hDev);
      if(!d->name[0]||!d->inf[0])continue;
      scpyn(d->type,typeName(cls),48);
      d->dir[0]=0;d->compat=1;
      d->third=isOemInf(d->inf)||!scontainsi(d->provider,"microsoft");
      d->checked=d->third;
      ndev++;
    }
    RegCloseKey(hCls);
  }
  RegCloseKey(hClass);
}
/* 还原模式: 扫描 DriversBackUp 里的驱动包 */
static void scanBackup(void){
  ndev=0;
  char root[400];pathJoin(root,exeDir,"DriversBackUp");
  char pat[420];pathJoin(pat,root,"*.*");
  WIN32_FIND_DATAA fd;HANDLE h=FindFirstFileA(pat,&fd);
  if(h!=INVALID_HANDLE_VALUE){
    do{
      if(!(fd.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY))continue;
      if(!scmpi(fd.cFileName,".")||!scmpi(fd.cFileName,".."))continue;
      char dir[420];pathJoin(dir,root,fd.cFileName);
      char ipat[440];pathJoin(ipat,dir,"*.inf");
      WIN32_FIND_DATAA ifd;HANDLE ih=FindFirstFileA(ipat,&ifd);
      if(ih==INVALID_HANDLE_VALUE)continue;
      do{
        if(ndev>=MAXDEV)break;
        Dev*d=&devs[ndev];
        scpy(d->type,"驱动包");scpyn(d->name,fd.cFileName,192);
        scpyn(d->inf,ifd.cFileName,80);scpyn(d->dir,dir,320);
        char ip[460];pathJoin(ip,dir,ifd.cFileName);
        InfInfo info;parseInfInfo(ip,&info);
        scpyn(d->provider,info.provider,128);
        d->third=1;d->checked=1;d->compat=infCompat(ip);
        ndev++;
      }while(FindNextFileA(ih,&ifd));
      FindClose(ih);
    }while(FindNextFileA(h,&fd));
    FindClose(h);
  }
}

/* ---------- 列表 ---------- */
static int showThirdOnly(void){return SendMessageA(hChkMs,BM_GETCHECK,0,0)==BST_CHECKED;}
static void fillList(void){
  fillingList=1;
  SendMessageA(hList,WM_SETREDRAW,FALSE,0);
  ListView_DeleteAllItems(hList);
  int shown=0;
  for(int i=0;i<ndev;i++){
    if(showThirdOnly()&&!restoreMode&&!devs[i].third)continue;
    LVITEMA it;memset(&it,0,sizeof(it));
    it.mask=LVIF_TEXT|LVIF_PARAM;it.iItem=shown;it.lParam=i;it.pszText=devs[i].type;
    int wantChecked=devs[i].checked;
    int row=ListView_InsertItem(hList,&it);
    ListView_SetItemText(hList,row,1,devs[i].name);
    ListView_SetItemText(hList,row,2,devs[i].inf);
    ListView_SetCheckState(hList,row,wantChecked);
    shown++;
  }
  SendMessageA(hList,WM_SETREDRAW,TRUE,0);
  fillingList=0;
  InvalidateRect(hList,0,TRUE);
  /* 同步全选框 */
  int all=shown>0;
  for(int r=0;r<shown;r++){LVITEMA it;memset(&it,0,sizeof(it));it.mask=LVIF_PARAM;it.iItem=r;ListView_GetItem(hList,&it);if(!devs[it.lParam].checked)all=0;}
  SendMessageA(hChkAll,BM_SETCHECK,all?BST_CHECKED:BST_UNCHECKED,0);
  char s[256];
  if(restoreMode){scpy(s,"还原模式: 共 ");scatint(s,shown);scat(s," 个驱动包, 勾选后点「还原」安装; 点「备份」返回设备列表");}
  else{scpy(s,"就绪: 共 ");scatint(s,shown);scat(s," 个设备");if(showThirdOnly())scat(s," (仅非微软驱动)");scat(s,", 勾选后点「备份」");}
  setStatus(s);
}
static void showInfo(int idx){
  char line[320];
  if(idx<0||idx>=ndev){for(int i=0;i<4;i++)SetWindowTextA(hInfo[i],"");return;}
  Dev*d=&devs[idx];
  char infPath[460];
  if(restoreMode)pathJoin(infPath,d->dir,d->inf);
  else{char t[400];pathJoin(t,winDir,"inf");pathJoin(infPath,t,d->inf);}
  wowOff();InfInfo info;int ok=parseInfInfo(infPath,&info);wowOn();
  const char*prov=info.provider[0]?info.provider:d->provider;
  scpy(line,"驱动发布厂商: ");scat(line,prov[0]?prov:"(未知)");SetWindowTextA(hInfo[0],line);
  scpy(line,"驱动发布日期: ");scat(line,info.date[0]?info.date:"(未知)");SetWindowTextA(hInfo[1],line);
  scpy(line,"驱动程序版本: ");scat(line,info.ver[0]?info.ver:"(未知)");SetWindowTextA(hInfo[2],line);
  scpy(line,"微软数字签名: ");scat(line,info.catalog[0]?info.catalog:"无");
  if(restoreMode&&!d->compat)scat(line,"  [不兼容当前系统]");
  SetWindowTextA(hInfo[3],line);
  (void)ok;
}

/* ---------- 备份 ---------- */
static void writeBat(const char*root){
  char p[440];pathJoin(p,root,"一键还原.bat");
  writeAll(p,
    "@echo off\r\n"
    "chcp 936 >nul\r\n"
    "net session >nul 2>&1\r\n"
    "if errorlevel 1 (echo 请右键以管理员身份运行本文件 & pause & exit /b)\r\n"
    "echo 正在还原驱动, 请稍候...\r\n"
    "pnputil /add-driver \"%~dp0*.inf\" /subdirs /install\r\n"
    "if not errorlevel 1 goto done\r\n"
    "echo pnputil 不可用, 改用 setupapi 逐个安装...\r\n"
    "for /r \"%~dp0\" %%i in (*.inf) do rundll32 setupapi,InstallHinfSection DefaultInstall 132 \"%%i\"\r\n"
    ":done\r\n"
    "echo 还原完成, 请重启电脑。\r\n"
    "pause\r\n");
}
static int findDriverStore(const char*inf,char*out){
  /* FileRepository\<infbase>.inf_* */
  char base[80];scpyn(base,basename(inf),80);
  int n=slen(base);if(n>4&&!scmpi(base+n-4,".inf"))base[n-4]=0;
  char repo[420];pathJoin(repo,sysDir,"DriverStore\\FileRepository");
  char pat[480];scpy(pat,repo);scat(pat,"\\");scat(pat,base);scat(pat,".inf_*");
  WIN32_FIND_DATAA fd;HANDLE h=FindFirstFileA(pat,&fd);
  if(h==INVALID_HANDLE_VALUE){
    scpy(pat,repo);scat(pat,"\\");scat(pat,base);scat(pat,"_*");
    h=FindFirstFileA(pat,&fd);
    if(h==INVALID_HANDLE_VALUE)return 0;
  }
  int found=0;
  do{
    if(fd.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY){
      pathJoin(out,repo,fd.cFileName);found=1;break;
    }
  }while(FindNextFileA(h,&fd));
  FindClose(h);return found;
}
static void doBackup(void){
  char root[400];pathJoin(root,exeDir,"DriversBackUp");ensureDir(root);
  char report[8192];scpy(report,"Dj驱动备份1.0.2 备份报告\r\n\r\n");
  int done=0,missing=0,skipped=0;
  char doneInf[MAXDEV][80];int nDoneInf=0;
  wowOff();
  for(int i=0;i<ndev;i++){
    Dev*d=&devs[i];
    if(!d->checked)continue;
    if(showThirdOnly()&&!d->third)continue;
    int dup=0;for(int j=0;j<nDoneInf;j++)if(!scmpi(doneInf[j],d->inf))dup=1;
    if(dup){skipped++;continue;}
    scpyn(doneInf[nDoneInf++],d->inf,80);
    char folder[200];scpyn(folder,d->name,120);sanitize(folder);
    char dest[460];pathJoin(dest,root,folder);ensureDir(dest);
    int cnt=0;char miss[1024]="";int nmiss=0;
    char store[460];
    if(findDriverStore(d->inf,store)){
      copyDirRec(store,dest,0,&cnt);
    }else{
      /* 老方法: INF + SourceDisksFiles清单 */
      char infDir[400];pathJoin(infDir,winDir,"inf");
      char infSrc[460];pathJoin(infSrc,infDir,d->inf);
      char infDst[480];pathJoin(infDst,dest,basename(d->inf));
      if(copyStream(infSrc,infDst))cnt++;
      else{scat(miss,basename(d->inf));scat(miss," ");nmiss++;}
      int len;char*buf=readAll(infSrc,&len);
      if(buf){
        static char files[256][96];
        int nf=infFileList(buf,files,256);
        /* catalog文件也带上 */
        char cat[128];if(infGet(buf,"Version","CatalogFile",cat,128)){infResolve(buf,cat,128);
          int exist=0;for(int j=0;j<nf;j++)if(!scmpi(files[j],basename(cat)))exist=1;
          if(!exist&&nf<256)scpyn(files[nf++],basename(cat),96);}
        char searchDirs[8][400];int nsd=0;
        pathJoin(searchDirs[nsd++],sysDir,"drivers");
        scpyn(searchDirs[nsd++],sysDir,400);
        pathJoin(searchDirs[nsd++],winDir,"inf");
        pathJoin(searchDirs[nsd++],winDir,"help");
        pathJoin(searchDirs[nsd++],winDir,"system");
        scpyn(searchDirs[nsd++],winDir,400);
        pathJoin(searchDirs[nsd++],sysDir,"spool\\drivers\\w32x86");
        pathJoin(searchDirs[nsd++],sysDir,"spool\\drivers\\x64");
        for(int f=0;f<nf;f++){
          if(!scmpi(files[f],basename(d->inf)))continue;
          int got=0;
          for(int s=0;s<nsd&&!got;s++){
            char src[480];pathJoin(src,searchDirs[s],files[f]);
            if(fileExists(src)){char dst[480];pathJoin(dst,dest,files[f]);if(copyStream(src,dst)){cnt++;got=1;}}
          }
          if(!got){scat(miss,files[f]);scat(miss," ");nmiss++;}
        }
        VirtualFree(buf,0,MEM_RELEASE);
      }
    }
    /* 驱动信息.txt */
    InfInfo info;char ip[480];pathJoin(ip,dest,basename(d->inf));parseInfInfo(ip,&info);
    char txt[1024];scpy(txt,"设备名称: ");scat(txt,d->name);
    scat(txt,"\r\n设备类型: ");scat(txt,d->type);
    scat(txt,"\r\n配置文件: ");scat(txt,d->inf);
    scat(txt,"\r\n驱动发布厂商: ");scat(txt,info.provider[0]?info.provider:d->provider);
    scat(txt,"\r\n驱动发布日期: ");scat(txt,info.date);
    scat(txt,"\r\n驱动程序版本: ");scat(txt,info.ver);
    scat(txt,"\r\n微软数字签名: ");scat(txt,info.catalog[0]?info.catalog:"无");
    scat(txt,"\r\n");
    char tp[480];pathJoin(tp,dest,"驱动信息.txt");writeAll(tp,txt);
    scat(report,d->name);scat(report," (");scat(report,d->inf);scat(report,") 复制 ");
    scatint(report,cnt);scat(report," 个文件");
    if(nmiss){scat(report,", 缺失: ");scat(report,miss);missing+=nmiss;}
    scat(report,"\r\n");
    done++;
  }
  wowOn();
  writeBat(root);
  scat(report,"\r\n共备份 ");scatint(report,done);scat(report," 个驱动");
  if(skipped){scat(report,", 去重跳过 ");scatint(report,skipped);scat(report," 个重复设备");}
  if(missing){scat(report,", 缺失文件 ");scatint(report,missing);scat(report," 个(见上)");}
  scat(report,"\r\n");
  char rp[440];pathJoin(rp,root,"备份报告.txt");writeAll(rp,report);
  char msg[512];scpy(msg,"备份完成: ");scatint(msg,done);scat(msg," 个驱动");
  if(skipped){scat(msg,", 去重 ");scatint(msg,skipped);scat(msg," 个");}
  if(missing){scat(msg,"\r\n缺失文件 ");scatint(msg,missing);scat(msg," 个, 详见备份报告.txt");}
  scat(msg,"\r\n位置: ");scat(msg,root);
  setStatus("备份完成");
  MessageBoxA(hMain,msg,"Dj驱动备份1.0.2",MB_OK|MB_ICONINFORMATION);
}

/* ---------- 还原 ---------- */
typedef BOOL(WINAPI*PFN_DiInstall)(HWND,LPCSTR,DWORD,PBOOL);
typedef BOOL(WINAPI*PFN_IsAdmin)(void);
static int isAdmin(void){
  HMODULE sh=LoadLibraryA("shell32.dll");if(!sh)return 1;
  PFN_IsAdmin f=(PFN_IsAdmin)GetProcAddress(sh,"IsUserAnAdmin");
  int r=f?f():1;FreeLibrary(sh);return r;
}
static void doRestore(void){
  int sel=0,incompat=0;
  for(int i=0;i<ndev;i++)if(devs[i].checked){sel++;if(!devs[i].compat)incompat++;}
  if(!sel){MessageBoxA(hMain,"请先勾选要还原的驱动包。","提示",MB_OK|MB_ICONINFORMATION);return;}
  if(incompat){
    char m[256];scpy(m,"有 ");scatint(m,incompat);scat(m," 个驱动包与当前系统位数/版本不兼容, 将跳过不安装。\r\n继续还原其余驱动吗?");
    if(MessageBoxA(hMain,m,"兼容检查",MB_YESNO|MB_ICONWARNING)!=IDYES)return;
  }
  if(!isAdmin()){
    if(MessageBoxA(hMain,"还原驱动需要管理员权限。\r\n点「是」以管理员身份重新打开本程序, 再进入还原。","提示",MB_YESNO|MB_ICONWARNING)==IDYES){
      HMODULE sh=LoadLibraryA("shell32.dll");
      typedef HINSTANCE(WINAPI*PFN_SE)(HWND,LPCSTR,LPCSTR,LPCSTR,LPCSTR,INT);
      PFN_SE se=sh?(PFN_SE)GetProcAddress(sh,"ShellExecuteA"):0;
      char self[400];GetModuleFileNameA(0,self,400);
      if(se&&(INT_PTR)se(hMain,"runas",self,0,0,SW_SHOW)>32)PostQuitMessage(0);
    }
    return;
  }
  HMODULE setup=LoadLibraryA("setupapi.dll");
  PFN_DiInstall di=setup?(PFN_DiInstall)GetProcAddress(setup,"DiInstallDriverA"):0;
  int ok=0,fail=0;
  for(int i=0;i<ndev;i++){
    Dev*d=&devs[i];
    if(!d->checked||!d->compat)continue;
    char ip[460];pathJoin(ip,d->dir,d->inf);
    char s[300];scpy(s,"正在还原: ");scat(s,d->name);setStatus(s);UpdateWindow(hMain);
    int r=0;
    if(di)r=di(hMain,ip,0,0);
    if(!r){
      /* 兜底: rundll32 setupapi InstallHinfSection */
      char cmd[700];scpy(cmd,"rundll32 setupapi,InstallHinfSection DefaultInstall 132 \"");scat(cmd,ip);scat(cmd,"\"");
      STARTUPINFOA si;PROCESS_INFORMATION pi;memset(&si,0,sizeof(si));si.cb=sizeof(si);
      if(CreateProcessA(0,cmd,0,0,FALSE,0,0,0,&si,&pi)){
        WaitForSingleObject(pi.hProcess,120000);
        DWORD ec=1;GetExitCodeProcess(pi.hProcess,&ec);
        CloseHandle(pi.hProcess);CloseHandle(pi.hThread);
        r=(ec==0);
      }
    }
    if(r)ok++;else fail++;
  }
  if(setup)FreeLibrary(setup);
  char msg[384];scpy(msg,"还原完成: 成功 ");scatint(msg,ok);scat(msg," 个");
  if(fail){scat(msg,", 失败 ");scatint(msg,fail);scat(msg," 个\r\n失败的可用设备管理器手动指向备份文件夹安装");}
  if(incompat){scat(msg,"\r\n跳过不兼容 ");scatint(msg,incompat);scat(msg," 个");}
  scat(msg,"\r\n建议重启电脑使驱动生效。");
  setStatus("还原完成");
  MessageBoxA(hMain,msg,"Dj驱动备份1.0.2",MB_OK|MB_ICONINFORMATION);
}

#include "update.inc.c"
/* ---------- 界面 ---------- */
#define IDC_LIST 1001
#define IDC_CHKMS 1002
#define IDC_CHKALL 1003
#define IDC_BK 1004
#define IDC_RS 1005
static HWND mkCtrl(const char*cls,const char*txt,DWORD style,int x,int y,int w,int h,int id){
  HWND c=CreateWindowExA(0,cls,txt,WS_CHILD|WS_VISIBLE|style,x,y,w,h,hMain,(HMENU)(INT_PTR)id,hInst,0);
  SendMessageA(c,WM_SETFONT,(WPARAM)hFont,TRUE);
  return c;
}
static void layout(void){
  RECT rc;GetClientRect(hMain,&rc);int W=rc.right,H=rc.bottom;
  MoveWindow(hList,8,8,W-16,H-190,TRUE);
  int by=H-172;
  MoveWindow(hChkMs,12,by,110,22,TRUE);
  MoveWindow(hChkAll,128,by,70,22,TRUE);
  MoveWindow(hBtnBk,52,by+34,110,30,TRUE);
  MoveWindow(hBtnRs,52,by+72,110,30,TRUE);
  /* 版本标识在按钮下方左侧由静态控件承载(创建时定宽) */
  int ix=230;
  for(int i=0;i<4;i++)MoveWindow(hInfo[i],ix+14,by+26+i*26,W-ix-30,22,TRUE);
MoveWindow(hStatus,0,H-24,W-124,24,TRUE);
  if(hUpdLink)MoveWindow(hUpdLink,W-124,H-24,124,24,TRUE);
  /* 信息分组框 */
  HWND grp=GetDlgItem(hMain,1010);
  if(grp)MoveWindow(grp,ix,by,W-ix-12,132,TRUE);
  HWND ver=GetDlgItem(hMain,1011);
  if(ver)MoveWindow(ver,12,by+108,200,22,TRUE);
}
static LRESULT CALLBACK WndProc(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp){
  switch(msg){
  case WM_CREATE:{
    hMain=hwnd;
    hFont=CreateFontA(-13,0,0,0,FW_NORMAL,0,0,0,GB2312_CHARSET,0,0,0,0,"宋体");
    INITCOMMONCONTROLSEX icc;icc.dwSize=sizeof(icc);icc.dwICC=ICC_LISTVIEW_CLASSES;
    InitCommonControlsEx(&icc);
    hList=CreateWindowExA(WS_EX_CLIENTEDGE,WC_LISTVIEWA,"",
      WS_CHILD|WS_VISIBLE|LVS_REPORT|LVS_SINGLESEL|LVS_SHOWSELALWAYS,
      8,8,640,320,hwnd,(HMENU)IDC_LIST,hInst,0);
    SendMessageA(hList,WM_SETFONT,(WPARAM)hFont,TRUE);
    ListView_SetExtendedListViewStyle(hList,LVS_EX_CHECKBOXES|LVS_EX_FULLROWSELECT|LVS_EX_GRIDLINES);
    const char*cols[3]={"设备类型","设备名称","配置文件"};
    int widths[3]={130,380,120};
    for(int i=0;i<3;i++){LVCOLUMNA c;memset(&c,0,sizeof(c));c.mask=LVCF_TEXT|LVCF_WIDTH;c.pszText=(char*)cols[i];c.cx=widths[i];ListView_InsertColumn(hList,i,&c);}
    hChkMs=mkCtrl("BUTTON","非微软驱动",BS_AUTOCHECKBOX,12,340,110,22,IDC_CHKMS);
    hChkAll=mkCtrl("BUTTON","全选",BS_AUTOCHECKBOX,128,340,70,22,IDC_CHKALL);
    SendMessageA(hChkMs,BM_SETCHECK,BST_CHECKED,0);
    SendMessageA(hChkAll,BM_SETCHECK,BST_CHECKED,0);
    hBtnBk=mkCtrl("BUTTON","备份",BS_OWNERDRAW,52,374,110,30,IDC_BK);
    hBtnRs=mkCtrl("BUTTON","还原",BS_PUSHBUTTON,52,412,110,30,IDC_RS);
    mkCtrl("BUTTON","驱动信息",BS_GROUPBOX,230,340,420,132,1010);
    for(int i=0;i<4;i++)hInfo[i]=mkCtrl("STATIC","",0,244,366+i*26,400,22,1020+i);
    mkCtrl("STATIC","A版·32位全系版",0,12,448,200,22,1011);
    hStatus=mkCtrl("STATIC","正在扫描驱动...",SS_SUNKEN|SS_LEFT,0,496,560,24,1030);
    hUpdLink=mkCtrl("STATIC","检查更新",SS_SUNKEN|SS_CENTER|SS_NOTIFY,560,496,120,24,1032);
    layout();
    return 0;}
  case WM_SIZE:layout();return 0;
  case WM_APP+1:
    scanDevices();fillList();
    if(ListView_GetItemCount(hList)>0){
      ListView_SetItemState(hList,0,LVIS_SELECTED|LVIS_FOCUSED,LVIS_SELECTED|LVIS_FOCUSED);
    }
    if(ndev>0){int f=0;for(int i=0;i<ndev;i++)if(devs[i].third){f=i;break;}showInfo(f);}
    checkUpdate(0);
    return 0;
  case WM_APP+2:
    if(wp==1){
      char s[128];scpy(s,"发现新版 ");scat(s,updVer);scat(s,", 点击右侧更新");
      setStatus(s);
      SetWindowTextA(hUpdLink,"点击更新");
      InvalidateRect(hStatus,0,TRUE);InvalidateRect(hUpdLink,0,TRUE);
      if(lp)doUpdate();
    }else if(lp){
      if(wp==0)MessageBoxA(hwnd,"已是最新版 " CUR_VER "。","检查更新",MB_OK|MB_ICONINFORMATION);
      else if(wp==2)MessageBoxA(hwnd,"暂未发布更新信息, 当前已是最新版。","检查更新",MB_OK|MB_ICONINFORMATION);
      else MessageBoxA(hwnd,"检查更新失败, 请检查网络。\r\n老系统(Win95-XP)不支持新版HTTPS, 无法在线更新属正常。","检查更新",MB_OK|MB_ICONWARNING);
      fillList();
    }
    updChecking=0;
    return 0;
  case WM_CTLCOLORSTATIC:
    if(updAvail&&((HWND)lp==hStatus||(HWND)lp==hUpdLink)){
      SetBkColor((HDC)wp,RGB(255,243,180));
      SetTextColor((HDC)wp,RGB(120,80,0));
      static HBRUSH yb=0;if(!yb)yb=CreateSolidBrush(RGB(255,243,180));
      return (LRESULT)yb;
    }
    break;
  case WM_NCLBUTTONDBLCLK:
    if(wp==HTCAPTION){checkUpdate(1);return 0;}
    break;
  case WM_COMMAND:{
    int id=LOWORD(wp);
    if(id==1032){if(updAvail)doUpdate();else checkUpdate(1);}
    else if(id==IDC_CHKMS&&!restoreMode){
      int thirdOnly=showThirdOnly();
      for(int i=0;i<ndev;i++)if(!thirdOnly||devs[i].third)devs[i].checked=1;
      fillList();
    }
    else if(id==IDC_CHKALL){
      int chk=SendMessageA(hChkAll,BM_GETCHECK,0,0)==BST_CHECKED;
      int cnt=ListView_GetItemCount(hList);
      for(int r=0;r<cnt;r++){
        LVITEMA it;memset(&it,0,sizeof(it));it.mask=LVIF_PARAM;it.iItem=r;ListView_GetItem(hList,&it);
        devs[it.lParam].checked=chk;ListView_SetCheckState(hList,r,chk);
      }
    }
    else if(id==IDC_BK){
      if(restoreMode){restoreMode=0;scanDevices();fillList();}
      else doBackup();
    }
    else if(id==IDC_RS){
      if(!restoreMode){
        restoreMode=1;scanBackup();fillList();
        if(ndev==0)MessageBoxA(hwnd,"没有找到备份。\r\n请把 DriversBackUp 文件夹放在本程序旁边再点还原。","提示",MB_OK|MB_ICONINFORMATION);
        else if(ListView_GetItemCount(hList)>0)ListView_SetItemState(hList,0,LVIS_SELECTED|LVIS_FOCUSED,LVIS_SELECTED|LVIS_FOCUSED);
      }else doRestore();
    }
    return 0;}
  case WM_NOTIFY:{
    NMHDR*nm=(NMHDR*)lp;
    if(nm->idFrom==IDC_LIST){
      if(nm->code==LVN_ITEMCHANGED){
        if(fillingList)return 0;
        NMLISTVIEW*lv=(NMLISTVIEW*)lp;
        if(lv->uChanged&LVIF_STATE){
          int idx=(int)lv->lParam;
          int chk=ListView_GetCheckState(hList,lv->iItem);
          if(idx>=0&&idx<ndev)devs[idx].checked=chk;
          if(lv->uNewState&LVIS_SELECTED)showInfo(idx);
          /* 同步全选框 */
          int cnt=ListView_GetItemCount(hList),all=cnt>0;
          for(int r=0;r<cnt;r++)if(!ListView_GetCheckState(hList,r))all=0;
          SendMessageA(hChkAll,BM_SETCHECK,all?BST_CHECKED:BST_UNCHECKED,0);
        }
      }
      else if(nm->code==NM_CUSTOMDRAW){
        NMLVCUSTOMDRAW*cd=(NMLVCUSTOMDRAW*)lp;
        if(cd->nmcd.dwDrawStage==CDDS_PREPAINT)return CDRF_NOTIFYITEMDRAW;
        if(cd->nmcd.dwDrawStage==CDDS_ITEMPREPAINT){
          int row=(int)cd->nmcd.dwItemSpec;
          if(cd->nmcd.uItemState&CDIS_SELECTED){cd->clrTextBk=RGB(205,234,228);cd->clrText=RGB(0,0,0);}
          else if(row%2==1){cd->clrTextBk=RGB(244,247,247);cd->clrText=RGB(34,34,34);}
          else{cd->clrTextBk=RGB(255,255,255);cd->clrText=RGB(34,34,34);}
          return CDRF_NEWFONT;
        }
      }
    }
    return 0;}
  case WM_DRAWITEM:{
    DRAWITEMSTRUCT*di=(DRAWITEMSTRUCT*)lp;
    if(di->CtlID==IDC_BK){
      HBRUSH br=CreateSolidBrush(di->itemState&ODS_SELECTED?RGB(11,94,84):RGB(15,118,110));
      FillRect(di->hDC,&di->rcItem,br);DeleteObject(br);
      FrameRect(di->hDC,&di->rcItem,(HBRUSH)GetStockObject(WHITE_BRUSH));
      SetBkMode(di->hDC,TRANSPARENT);SetTextColor(di->hDC,RGB(255,255,255));
      SelectObject(di->hDC,hFont);
      DrawTextA(di->hDC,"备  份",-1,&di->rcItem,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
      return TRUE;
    }
    return 0;}
  case WM_DESTROY:PostQuitMessage(0);return 0;
  }
  return DefWindowProcA(hwnd,msg,wp,lp);
}
void __stdcall entry(void){
  hInst=GetModuleHandleA(0);
  char self[400];GetModuleFileNameA(0,self,400);
  scpyn(exeDir,self,320);
  char*bs=exeDir;char*last=0;while(*bs){if(*bs=='\\')last=bs;bs++;}
  if(last)*last=0;else scpy(exeDir,".");
  GetWindowsDirectoryA(winDir,320);
  GetSystemDirectoryA(sysDir,320);
  /* 动态探测新系统能力(老系统没有这些API) */
  HMODULE k=GetModuleHandleA("kernel32.dll");
  PFN_IsWow64 pIsWow=(PFN_IsWow64)GetProcAddress(k,"IsWow64Process");
  if(pIsWow){BOOL w=FALSE;pIsWow(GetCurrentProcess(),&w);isWow64=w;}
  pWow64Dis=(PFN_Wow64Dis)GetProcAddress(k,"Wow64DisableWow64FsRedirection");
  pWow64Rev=(PFN_Wow64Rev)GetProcAddress(k,"Wow64RevertWow64FsRedirection");
  typedef void(WINAPI*PFN_GNSI)(SYSTEM_INFO*);
  PFN_GNSI gnsi=(PFN_GNSI)GetProcAddress(k,"GetNativeSystemInfo");
  if(gnsi){SYSTEM_INFO si;gnsi(&si);nativeArch=si.wProcessorArchitecture;}
  else nativeArch=0;
  WNDCLASSA wc;memset(&wc,0,sizeof(wc));
  wc.lpfnWndProc=WndProc;wc.hInstance=hInst;
  wc.hIcon=LoadIconA(hInst,MAKEINTRESOURCEA(1));
  wc.hCursor=LoadCursorA(0,IDC_ARROW);
  wc.hbrBackground=(HBRUSH)(COLOR_BTNFACE+1);
  wc.lpszClassName="DjDriverA";
  RegisterClassA(&wc);
  HWND hwnd=CreateWindowExA(0,"DjDriverA","Dj驱动备份1.0.2 · A版 VX :adjlevis",
    WS_OVERLAPPEDWINDOW, CW_USEDEFAULT,CW_USEDEFAULT,692,552,0,0,hInst,0);
  ShowWindow(hwnd,SW_SHOW);UpdateWindow(hwnd);
  PostMessageA(hwnd,WM_APP+1,0,0); /*窗口先出,列表后填*/
  MSG m;
  while(GetMessageA(&m,0,0,0)>0){TranslateMessage(&m);DispatchMessageA(&m);}
  ExitProcess(0);
}
