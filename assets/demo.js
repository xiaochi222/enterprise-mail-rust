'use strict';
(() => {
  const en = new URLSearchParams(location.search).get('lang') === 'en';
  const t = (cn,eng) => en ? eng : cn;
  const groups = [
    ['inbox','product', '09:42', t('产品组','Product'), t('设计评审 · 收件箱交互方案','Design review · inbox navigation'),
     t('大家好，\n\n本周评审安排在周三下午两点，地点是三层小会议室。我们将一起确认移动端收件箱的搜索和筛选方式。\n\n请提前浏览附件中的三个使用场景，在会上分享你的建议。谢谢！','Hi team,\n\nLet’s meet in the third-floor meeting room on Wednesday at 2 pm to review search and filters for the mobile inbox.\n\nThe attachment outlines three tasks. Please bring your suggestions to the session.'),
     t('评审议程.txt','review-notes.txt'), t('1. 按发件人查找邮件\n2. 查看附件信息\n3. 切换到待审核列表','1. Search by sender\n2. Check attachments\n3. View the review queue')],
    ['inbox','admin','09:16',t('行政部','Office'),t('会议室预约规则更新','Meeting room reservations'),t('各位同事，\n\n下周起，二号会议室开始试用新的预约方式。请在预约时填写参会人数，离开前将白板擦净。\n\n感谢配合。','Starting next week, please include the number of attendees when booking meeting room two. Remember to clear the whiteboard before leaving.')],
    ['inbox','help','08:35',t('技术支持','Support'),t('新电脑领取提醒','Laptop pickup'),t('你好，\n\n新电脑已经准备完毕。请于工作日带上工牌，到服务台领取。初次登录后请开启双因素认证。','Your new laptop is ready. Bring your employee badge to the service desk during office hours. Please enable two-factor authentication after signing in.')],
    ['inbox','news',t('昨天','Yesterday'),t('编辑部','Editorial'),t('团队周刊 · 新项目进展','Team weekly · project updates'),t('本周内测已完成，感谢各组提交的使用反馈。下一个版本会改进审批记录查询和移动端操作。','Our internal trial is complete. Thank you for your feedback on review history and mobile access.')],
    ['inbox','team',t('昨天','Yesterday'),t('项目分发组','Project team'),t('欢迎加入项目组','Welcome to the project'),t('欢迎加入团队！\n\n项目例会在每周一上午举行。你已加入项目分发组，发给这个组地址的通知会投递到你的个人邮箱。','Welcome to our team. We meet every Monday morning. Updates sent to the project distribution group will arrive in your inbox.')],
    ['review','finance','10:12',t('财务部','Finance'),t('季度预算草案 · 内部资料','Draft budget · internal only'),t('本季度的初步预算已经整理完毕。以下内容仅供项目负责人讨论，请在例会前检查分类是否完整。','The draft budget is ready for project leads. Please review the expense categories before the meeting. Internal only.'),t('项目分类.csv','categories.csv'),t('类别,状态\n设备,待确认\n办公,待确认','Category,Status\nEquipment,Pending\nOffice,Pending'),t('主题命中敏感词「内部资料」，等待审核员确认。','Subject matched the keyword “internal only”. Awaiting review.')],
    ['review','dev','09:20',t('研发组','Development'),t('桌面客户端构建包','Desktop client build'),t('应用构建已完成，附件为候选版本信息，供质量小组核对。','The latest build is ready for review by the quality team.'),'client.zip',t('压缩文件 · 仅展示文件名，未提供下载。','Archive name only. No download is available.'),t('附件类型为 .zip，触发压缩包审核。','The .zip file triggered the archive review rule.')],
    ['review','training','08:40',t('培训组','Training'),t('培训日程重新确认','Training dates'),t('各位同事，请查看最新培训安排，并预留周四上午的时间。','Please reserve Thursday morning for the next team training session.'),'','',t('收件人为启用审核的分发组，放行后才会投递给成员。','The distribution group requires approval before delivery.')],
    ['held','team','09:52',t('项目分发组','Project team'),t('里程碑时间确认','Milestone dates confirmed'),t('内部评审将于本周五结束，确定后的时间表会在例会上公布。','The internal review closes on Friday. We will confirm the schedule at the team meeting.'),'','',t('已放行。审核员确认收件范围正确，已投递到项目组。','Approved. The reviewer confirmed the recipients before delivery.')],
    ['held','support',t('昨天','Yesterday'),t('用户支持','User support'),t('历史记录导出申请','History export request'),t('请协助核对导出范围，当前申请仍需补充说明。','Please confirm the scope of the requested export.'),'','',t('已拒绝。需要补充使用范围后重新申请。','Rejected. Please specify the scope and submit a new request.')]
  ];
  const $ = s => document.querySelector(s);
  const folders = [...document.querySelectorAll('[data-folder]')];
  const search = $('.mail-list input');
  const panel = $('#selection');
  let folder = 'inbox', current = 0;
  const el = (tag,txt,cls) => {
    const item = document.createElement(tag);
    if(cls) item.className = cls;
    item.textContent = txt || '';
    return item;
  };
  const labels={inbox:t('收件箱','Inbox'),review:t('待审核','Pending'),held:t('已审核','Reviewed')};
  if(en) {
    document.documentElement.lang='en';
    document.title='Read-only demo | Enterprise Mail Rust';
    $('#demo-title').textContent='Read-only demo';
    $('#demo-disclaimer').textContent='Sample data · No live mail connection';
    $('#folder-head').textContent='Team mail';
    $('#demo-tips span').textContent='Open Pending to see rule matches and attachments.';
    $('#demo-tips a').textContent='Product screenshots';
    search.placeholder='Search subject or sender';
    search.setAttribute('aria-label',search.placeholder);
    $('.language').href='/enterprise-mail-rust/demo/';
    $('.language').textContent='中文';
    $('.folders').setAttribute('aria-label','Folders');
    const nav=$('#menu');
    nav.replaceChildren();
    for (const [name,path] of [['Overview','en/'],['Deploy','en/#deploy'],['Features','en/#features'],['License','en/#license']]){
      const a=el('a',name);a.href='/enterprise-mail-rust/'+path;nav.append(a);
    }
  }
  function show() {
    const r=groups[current];
    if (!r) {panel.replaceChildren(el('p',t('未找到邮件，请换个关键词。','No results. Try a different keyword.')));return}
    const [,from,time,name,title,body,file,excerpt,rule]=r;
    const status=folder==='held' ? (from==='team'?t('已放行','Approved'):t('已拒绝','Rejected')) : labels[folder];
    panel.replaceChildren(el('span',status,'phase '+(folder==='review'?'partial':from==='support'?'':'ready')),el('h2',title),el('p',name+' <'+from+'@team.test> · '+time,'from'));
    if(rule) panel.append(el('div',rule,'explanation'));
    panel.append(el('p',body));
    if(file){
      const box=el('details','','file');
      box.append(el('summary',t('查看附件信息','View attachment')+' · '+file),el('p',excerpt));
      panel.append(box);
    }
  }
  function render() {
    const q=search.value.toLowerCase().trim();
    const rows=groups.map((r,i)=>({r,i})).filter(({r})=>r[0]===folder&&(r[1]+'@team.test '+r[3]+' '+r[4]).toLowerCase().includes(q));
    if (!rows.some(v=>v.i===current)) current=rows[0]?.i??-1;
    const list=$('#messages');
    list.replaceChildren();
    if(!rows.length)list.append(el('p',t('没有匹配的邮件','No matching messages')));
    for(const {r,i} of rows) {
      const b=el('button');b.type='button';
      const line=el('small',r[3]);line.append(el('span',r[2]));
      b.append(line,el('strong',r[4]));
      b.setAttribute('aria-pressed',String(i===current));
      b.addEventListener('click',()=>{
        current=i;
        for (const item of list.children) item.setAttribute('aria-pressed',String(item===b));
        show();
        if(matchMedia('(max-width: 760px)').matches)panel.scrollIntoView({block:'nearest'});
      });
      list.append(b);
    }
    list.scrollTop=0;
    show();
  }
  folders.forEach(b=>{
    b.querySelector('span').textContent=labels[b.dataset.folder];
    b.addEventListener('click',()=>{
      folder=b.dataset.folder;
      search.value='';
      folders.forEach(x=>x.setAttribute('aria-pressed',String(x===b)));
      render();
    });
  });
  search.addEventListener('input',render);
  render();
})();
