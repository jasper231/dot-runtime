// Native desktop shell only: additive trigger, original V1 HTML remains byte-identical.
document.addEventListener('DOMContentLoaded',()=>{
 const header=document.querySelector('main > header');
 if(!header||!window.ipc)return;
 const button=document.createElement('button');
 button.type='button';button.id='desktop-floating-trigger';
 button.textContent='贴边 / Edge';button.setAttribute('aria-label','打开贴边监控 / Open edge monitor');
 button.title='Open docked edge monitor';
 button.style.cssText='align-self:center;white-space:nowrap;padding:5px 9px;font:11px system-ui;color:inherit;background:transparent;border:1px solid currentColor;border-radius:7px;cursor:pointer;margin:4px;';
 button.addEventListener('click',()=>window.ipc.postMessage('open-floating'));
 header.appendChild(button);
 const sync=()=>{
  const lang=document.documentElement.lang.toLowerCase().startsWith('zh')?'zh':'en';
  const theme=document.documentElement.dataset.theme==='light'?'light':'dark';
  button.textContent=lang==='zh'?'浮窗模式':'Floating';
  button.setAttribute('aria-label',lang==='zh'?'切换至贴边浮窗':'Switch to floating mode');
  button.title=button.getAttribute('aria-label');
  window.ipc.postMessage('prefs:'+lang+':'+theme);
 };
 const observer=new MutationObserver(sync);
 observer.observe(document.documentElement,{attributes:true,attributeFilter:['lang','data-theme']});
 sync();
});
