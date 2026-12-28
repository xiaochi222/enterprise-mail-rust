#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
邮件服务器钩子 - 自动记录邮件收发
用于Postfix/Dovecot邮件服务器,自动捕获所有收发邮件并记录到数据库
"""

import sys
import os

# 设置默认编码
os.environ['PYTHONIOENCODING'] = 'utf-8'

import email
import json
from email.parser import BytesParser
from email.utils import getaddresses
import base64
import re
from email.policy import default
import psycopg2
from datetime import datetime
import socket
import logging
from logging.handlers import RotatingFileHandler
from pathlib import Path

sys.path.insert(0, '/opt/mail')
from policy import Denied, event, plan
from delivery import deliver, Unconfirmed


def report_pipe_error(message):
    """The pipe reader may close early. A diagnostic must not change the exit status."""
    try:
        os.write(2, message.encode('utf-8', errors='replace')[:600] + b'\n')
    except OSError:
        pass

# Postfix reserves pipe output for the delivery result; write diagnostics to a file.
logging.raiseExceptions = False
debug_logger = logging.getLogger('mail_hook_debug')
debug_logger.propagate = False
try:
    DEBUG_LOG_FILE = os.environ.get('MAIL_LOG_FILE', '/var/spool/postfix/mail_hook_logs/debug.log')
    debug_logger.setLevel(logging.WARNING)
    handler = RotatingFileHandler(DEBUG_LOG_FILE, maxBytes=10*1024*1024, backupCount=3)
    handler.setFormatter(logging.Formatter('%(asctime)s [%(levelname)s] %(message)s'))
    debug_logger.addHandler(handler)
except Exception as e:
    report_pipe_error(f"[警告] 初始化调试日志失败: {e}")
    debug_logger.addHandler(logging.NullHandler())

# Postfix 会清理环境。钩子只读取本容器为 vmail 准备的独立凭据。
def get_db():
    return psycopg2.connect(
        host="postgres", port=5432, user="mailhook", dbname="mail",
        password=Path("/run/mail-hook-password").read_text(encoding="ascii").strip(),
        connect_timeout=8, application_name="mailhook",
    )

def get_email_size(msg):
    """获取邮件大小(字节)"""
    try:
        return len(msg.as_bytes())
    except:
        # 如果as_bytes()失败(通常是编码问题),使用as_string()
        return len(msg.as_string().encode('utf-8'))

def get_attachments_info(msg):
    """获取附件信息"""
    attachments = []
    attachment_count = 0

    for part in msg.walk():
        if part.get_content_maintype() == 'multipart':
            continue

        # 检查是否是附件（通过多种方式判断）
        content_disposition = part.get('Content-Disposition', '')
        filename = part.get_filename()

        # 1. 有Content-Disposition且包含attachment
        # 2. 或者有filename
        is_attachment = False
        if 'attachment' in content_disposition.lower():
            is_attachment = True
        elif filename:
            # 即使没有attachment，但有filename也认为是附件
            is_attachment = True

        if not is_attachment:
            continue

        if is_attachment:
            filename = filename or 'attachment.bin'
            attachment_count += 1
            # 获取文件扩展名和类型
            file_ext = filename.rsplit('.', 1)[-1].lower() if '.' in filename else ''
            content_type = part.get_content_type() or 'application/octet-stream'

            try:
                payload = part.get_payload(decode=True)
                file_size = len(payload) if payload else 0
            except:
                file_size = 0

            debug_logger.debug(f"[附件检测] 发现附件: {filename}, 类型: {content_type}, 大小: {file_size}")

            attachments.append({
                '附件名称': filename,
                '附件类型': content_type,
                '附件大小': file_size,
                '文件扩展名': file_ext
            })

    debug_logger.debug(f"[附件检测] 共检测到 {attachment_count} 个附件")
    return attachment_count, json.dumps(attachments, ensure_ascii=False) if attachments else None

def get_email_body(msg):
    """Decode the declared character set of the plain-text or HTML body."""
    import html

    part = msg.get_body(preferencelist=('plain', 'html'))
    if part is None:
        return '', 'text'
    payload = part.get_payload(decode=True) or b''
    try:
        body = payload.decode(part.get_content_charset() or 'utf-8', errors='replace')
    except LookupError:
        body = payload.decode('utf-8', errors='replace')
    if part.get_content_type() == 'text/html':
        return html.unescape(re.sub(r'<[^>]+>', ' ', body)), 'html'
    return body, 'text'


def extract_email_info(raw_email, direction="发送"):
    """从原始邮件中提取信息"""
    if isinstance(raw_email, str):
        raw_email = raw_email.encode('utf-8')
    msg = BytesParser(policy=default).parsebytes(raw_email)
    try:
        archived = raw_email.decode('utf-8')
        if '\x00' in archived or archived.startswith('!mail-system-base64!\n'):
            archived = '!mail-system-base64!\n' + base64.b64encode(raw_email).decode('ascii')
    except UnicodeDecodeError:
        archived = '!mail-system-base64!\n' + base64.b64encode(raw_email).decode('ascii')

    # 基本信息
    sender = msg.get('From', '')
    recipients = msg.get('To', '')
    cc = msg.get('Cc', '')
    bcc = msg.get('Bcc', '')
    subject = msg.get('Subject', '无主题')
    message_id = msg.get('Message-ID', '')

    # 邮件大小和附件
    email_size = len(raw_email)
    attachment_count, attachment_list = get_attachments_info(msg)

    debug_logger.debug(f"[邮件解析] 附件数量: {attachment_count}, 附件列表: {attachment_list}")

    # 邮件正文
    body, body_type = get_email_body(msg)

    # 邮件头信息
    headers = {
        'Message-ID': message_id,
        'Subject': subject,
        'From': sender,
        'To': recipients,
        'Date': msg.get('Date', ''),
        'Content-Type': msg.get('Content-Type', '')
    }

    result = {
        '发件人': sender,
        '收件人': recipients,
        '抄送人': cc if cc else None,
        '密送人': bcc if bcc else None,
        '邮件主题': subject,
        '邮件大小': email_size,
        '附件数量': attachment_count,
        '附件列表': attachment_list,
        '是否包含附件': 1 if attachment_count > 0 else 0,
        '邮件正文': body,
        '邮件正文类型': body_type,
        '邮件头信息': json.dumps(headers, ensure_ascii=False),
        '邮件原始内容': archived,
        '邮件内容摘要': body[:200] if body else None
    }

    debug_logger.debug(f"[邮件解析] 返回email_info, 附件列表字段: {result['附件列表']}")
    return {k: v.replace('\x00', '\ufffd').replace('\\u0000', '\\ufffd') if isinstance(v, str) and k != '邮件原始内容' else v
            for k, v in result.items()}

def get_account_id(email_address):
    """根据邮箱地址获取账号ID"""
    conn = get_db()
    cursor = conn.cursor()
    try:
        cursor.execute("SELECT id FROM 邮箱账号凭证 WHERE 邮箱地址 = %s", (email_address,))
        result = cursor.fetchone()
        return result[0] if result else None
    finally:
        cursor.close()
        conn.close()

def check_sensitive_words(text):
    """
    检查文本中的敏感词
    返回: (风险等级, 匹配的敏感词列表, 最高处理动作)
    """
    if not text:
        return '无', [], None

    conn = get_db()
    cursor = conn.cursor()

    try:
        # 获取所有启用的敏感词规则
        cursor.execute("""
            SELECT 关键词, 风险级别, 处理动作
            FROM 敏感词库
            WHERE 状态 = 1 AND 规则类型 = '敏感词'
        """)
        sensitive_words = cursor.fetchall()

        matched_words = []
        max_risk_level = '无'
        max_action = None

        # 风险等级排序
        risk_levels = {'无': 0, '低': 1, '中': 2, '高': 3, '严重': 4}
        actions = {'告警': 1, '审核': 2, '拦截': 3}

        # 检查每个敏感词
        for word, risk, action in sensitive_words:
            if word in text:
                matched_words.append({
                    'keyword': word,
                    'risk_level': risk,
                    'action': action
                })

                # 更新最高风险等级
                if risk_levels.get(risk, 0) > risk_levels.get(max_risk_level, 0):
                    max_risk_level = risk

                # 更新最高处理动作
                if not max_action or actions.get(action, 0) > actions.get(max_action, 0):
                    max_action = action

        return max_risk_level, matched_words, max_action

    except Exception as e:
        raise RuntimeError('读取敏感词规则失败') from e
    finally:
        cursor.close()
        conn.close()

def check_attachment_filters(attachments_info, attachment_count, total_size, raw=None):
    """
    检查附件是否触发过滤规则
    参数:
        attachments_info: 附件信息列表 [{'filename': 'xxx.pdf', 'size': 1024}, ...]
        attachment_count: 附件数量
        total_size: 附件总大小(字节)
    返回: (风险等级, 匹配的规则列表, 最高处理动作)
    """
    if not attachments_info:
        attachments_info = []

    conn = get_db()
    cursor = conn.cursor()

    try:
        # 获取所有启用的附件过滤规则（状态=1表示启用，NULL也视为启用）
        cursor.execute("""
            SELECT 关键词, 风险级别, 处理动作, 附件过滤条件
            FROM 敏感词库
            WHERE (状态 = 1 OR 状态 IS NULL) AND 规则类型 = '附件过滤'
        """)
        filter_rules = cursor.fetchall()

        debug_logger.debug(f"[附件过滤] 找到 {len(filter_rules)} 条附件过滤规则")

        matched_rules = []
        max_risk_level = '无'
        max_action = None

        # 风险等级排序
        risk_levels = {'无': 0, '低': 1, '中': 2, '高': 3, '严重': 4}
        actions = {'告警': 1, '审核': 2, '拦截': 3}

        # 检查每个过滤规则
        for rule_name, risk, action, filter_condition_json in filter_rules:
            debug_logger.debug(f"[附件过滤] 检查规则: {rule_name}, 风险级别: {risk}, 处理动作: {action}")
            try:
                filter_condition = filter_condition_json or {}
                filter_type = filter_condition.get('filter_type')

                matched = False
                match_detail = ""

                # 1. 检查是否有附件
                if filter_type == 'has_attachment':
                    if attachment_count > 0:
                        matched = True
                        match_detail = f"包含{attachment_count}个附件"

                # 2. 检查附件扩展名
                elif filter_type == 'extension':
                    extensions = filter_condition.get('extensions', [])
                    matched_files = []
                    for att in attachments_info:
                        # 兼容新旧字段名
                        filename = att.get('附件名称') or att.get('filename', '')
                        # 获取文件扩展名(小写)
                        ext = filename.rsplit('.', 1)[-1].lower() if '.' in filename else ''
                        if ext in [e.lower() for e in extensions]:
                            matched = True
                            matched_files.append(filename)

                    if matched:
                        match_detail = f"包含{len(matched_files)}个匹配文件: {', '.join(matched_files[:3])}"
                        if len(matched_files) > 3:
                            match_detail += f" 等{len(matched_files)}个文件"

                # 3. 检查附件大小
                elif filter_type == 'size':
                    max_size_mb = filter_condition.get('max_size_mb', 0)
                    if max_size_mb > 0 and total_size > max_size_mb * 1024 * 1024:
                        matched = True
                        match_detail = f"附件总大小{total_size / 1024 / 1024:.2f}MB，超过限制{max_size_mb}MB"

                # 4. 检查附件数量
                elif filter_type == 'count':
                    max_count = filter_condition.get('max_count', 0)
                    if max_count > 0 and attachment_count > max_count:
                        matched = True
                        match_detail = f"附件数量{attachment_count}个，超过限制{max_count}个"

                # 如果匹配，添加到结果
                if matched:
                    matched_rules.append({
                        'keyword': rule_name,
                        'risk_level': risk,
                        'action': action,
                        'detail': match_detail
                    })

                    debug_logger.debug(f"[附件过滤] 规则匹配! {rule_name}: {match_detail}")

                    # 更新最高风险等级
                    if risk_levels.get(risk, 0) > risk_levels.get(max_risk_level, 0):
                        max_risk_level = risk

                    # 更新最高处理动作
                    if not max_action or actions.get(action, 0) > actions.get(max_action, 0):
                        max_action = action

            except (TypeError, ValueError, AttributeError) as exc:
                raise ValueError('附件过滤条件无效') from exc

        # The separate /attachment-rules API uses extension lists, size in MiB,
        # item count, or a literal in a decoded text attachment.
        cursor.execute('SELECT 规则名称,规则类型,规则条件,处理动作 FROM 附件规则 WHERE 状态=1 ORDER BY id')
        texts = None
        for name, kind, value, action in cursor.fetchall():
            if kind == '文件类型':
                exts = {ext.strip().lstrip('.').lower() for ext in value.split(',')}
                matched = any(a.get('文件扩展名', '').lower() in exts for a in attachments_info)
            elif kind in ('文件大小', '附件数量'):
                threshold = int(value.strip())
                matched = total_size > threshold * 1024 * 1024 if kind == '文件大小' else attachment_count > threshold
            elif kind == '内容检测':
                if texts is None:
                    texts = []
                    for part in BytesParser(policy=default).parsebytes(raw or b'').walk():
                        if part.get_content_maintype() == 'text' and (part.is_attachment() or part.get_filename()):
                            payload = part.get_payload(decode=True) or b''
                            try:
                                texts.append(payload.decode(part.get_content_charset() or 'utf-8', errors='replace'))
                            except LookupError:
                                texts.append(payload.decode('utf-8', errors='replace'))
                matched = any(value in text for text in texts)
            else:
                raise ValueError('Unknown attachment rule')
            if matched:
                risk = '低' if action == '告警' else '高'
                matched_rules.append(dict(keyword=name, risk_level=risk, action=action, detail=kind))
                if risk_levels[risk] > risk_levels[max_risk_level]:
                    max_risk_level = risk
                if actions[action] > actions.get(max_action, 0):
                    max_action = action

        debug_logger.debug(f"[附件过滤] 检测完成: 风险={max_risk_level}, 动作={max_action}, 匹配数={len(matched_rules)}")
        return max_risk_level, matched_rules, max_action

    except Exception as e:
        raise RuntimeError('读取附件规则失败') from e
    finally:
        cursor.close()
        conn.close()

def check_blackwhitelist_rules(sender, recipients, direction):
    """Apply outgoing rules to local senders and incoming rules to local recipients."""
    conn = get_db()
    try:
        with conn.cursor() as cursor:
            for target in [addr.strip() for addr in recipients.split(',') if addr.strip()]:
                pairs = [('接收', target, sender)]
                if direction == '发送':
                    pairs.insert(0, ('发送', sender, target))
                for rule_direction, owner, remote in pairs:
                    cursor.execute("""
                        SELECT r.规则名称, r.控制模式
                        FROM 邮箱账号黑白名单规则 r
                        LEFT JOIN 邮箱账号凭证 a ON a.邮箱地址 = %s
                        LEFT JOIN 企业域名 d ON d.域名 = %s
                        WHERE r.状态 = 1 AND r.控制方向 IN (%s, '双向')
                          AND (a.id IS NOT NULL OR d.id IS NOT NULL)
                          AND (r.应用对象类型 = '全部邮箱'
                               OR (r.应用对象类型 = '域名' AND r.应用对象id = d.id)
                               OR (r.应用对象类型 = '邮箱账号' AND r.应用对象id = a.id))
                          AND ((r.控制模式 = '黑名单') = EXISTS (
                              SELECT 1 FROM 邮箱账号列表 l WHERE l.规则id = r.id AND l.邮箱地址 = %s))
                        ORDER BY r.id LIMIT 1
                    """, (owner, owner.rpartition('@')[2], rule_direction, remote))
                    match = cursor.fetchone()
                    if match:
                        name, mode = match
                        return True, f"{rule_direction}{mode}: {remote}", name
        return False, None, None
    finally:
        conn.close()


def create_audit_record(cursor, mail_id, matched_words, risk_level, action, email_info, raw_email, held):
    """创建待审核邮件记录"""
    # 构建触发原因（区分敏感词和附件过滤）
    trigger_parts = []
    for rule in matched_words:
        category = {'blackwhitelist': '邮箱黑白名单', 'group': '分发组审核', 'review': '邮件审核规则', 'scan': '邮件隔离'}.get(
            rule.get('type'), '附件过滤' if rule.get('detail') else '敏感词')
        trigger_parts.append(f"{category}: {rule['keyword']}" + (f"({rule['detail']})" if rule.get('detail') else ''))
    trigger_reason = '检测到 ' + '；'.join(trigger_parts) if trigger_parts else '未知触发原因'

    # 获取默认审核人(可以配置为管理员邮箱)
    default_auditor = next((r['auditor'] for r in matched_words if r.get('auditor')), "admin@" + os.environ.get("MAIL_DOMAIN", "localhost"))

    # Never auto-release a message with an independent hold (content, address or group).
    timed = [r for r in matched_words if r.get('type') == 'review']
    hours = min((max(1, min(8760, r.get('hours') or 24)) for r in timed), default=24)
    on_expire = None
    if timed and held:
        if any(r.get('expired') == '自动拒绝' for r in timed):
            on_expire = '自动拒绝'
        elif len(timed) == len(matched_words) and all(r.get('expired') == '自动放行' for r in timed):
            on_expire = '自动放行'
            hours = max(max(1, min(8760, r.get('hours') or 24)) for r in timed)


    mail_file_path = None
    if held:
        if not raw_email:
            raise ValueError("缺少待审核邮件原文")
        mail_dir = '/var/spool/mail_audit'
        os.makedirs(mail_dir, exist_ok=True)
        mail_file_path = os.path.join(mail_dir, f"mail_{mail_id}.eml")
        with open(mail_file_path, 'wb') as spool:
            spool.write(raw_email if isinstance(raw_email, bytes) else raw_email.encode('utf-8'))

    # 插入待审核记录
    sql = """
        INSERT INTO 待审核邮件
        (邮件id, 发件人, 收件人, 抄送, 主题, 正文摘要, 邮件大小,
         审核人邮箱, 审核状态, 超时时间, 审核意见, 邮件原文路径, 附件信息, 风险级别, 触发规则, 到期动作)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s, %s, NOW() + %s * INTERVAL '1 hour', %s, %s, %s, %s, %s, %s)
    """

    # 构建审核意见(包含触发原因和处理建议)
    suggestion = {
        '拦截': '建议拦截,不允许发送',
        '审核': '需要人工审核',
        '告警': '已记录告警，未扣留邮件'
    }.get(action, '需要人工审核')

    audit_note = f"{trigger_reason}\n风险等级: {risk_level}\n处理建议: {suggestion}"

    # 构建触发规则文本
    trigger_rules_text = ', '.join([w['keyword'] for w in matched_words])

    # 获取附件信息
    attachment_info = email_info.get('附件列表', None)
    debug_logger.debug(f"[审核记录] 邮件ID={mail_id}, 附件信息={attachment_info}")

    # 确保触发规则不为空
    if not trigger_rules_text:
        trigger_rules_text = ', '.join([w['keyword'] for w in matched_words]) if matched_words else ''

    debug_logger.debug(f"[审核记录] 触发规则={trigger_rules_text}, 邮件原文路径={mail_file_path}")

    values = (
        str(mail_id),  # 邮件id
        email_info.get('发件人', ''),
        email_info.get('收件人', ''),
        email_info.get('抄送人', ''),
        (email_info.get('邮件主题') or '无主题')[:500],
        email_info.get('邮件内容摘要', '')[:200] if email_info.get('邮件内容摘要') else '',
        email_info.get('邮件大小', 0),
        default_auditor,  # 审核人邮箱
        "待审核" if held else "已放行",
        hours,  # 超时时间以数据库时区计算
        audit_note,  # 审核意见
        mail_file_path,  # 邮件原文路径
        attachment_info,  # 附件信息（JSON格式）
        risk_level,  # 风险级别
        trigger_rules_text[:255], on_expire
    )

    cursor.execute(sql, values)


def save_mail_record(email_info, direction="发送", protocol="SMTP", client_ip=None, server_ip=None, raw_email=None, awaiting_smtp=False, route=None):
    """保存邮件记录到数据库"""
    if debug_logger:
        debug_logger.info(f"===== save_mail_record 开始 =====")
        debug_logger.info(f"发件人: {email_info.get('发件人')}")
        debug_logger.info(f"收件人: {email_info.get('收件人')}")
        debug_logger.info(f"方向: {direction}")

    debug_logger.debug(f"[邮件记录] save_mail_record 开始执行: direction={direction}, protocol={protocol}")
    debug_logger.debug(f"[邮件记录] 发件人={email_info.get('发件人')}, 收件人={email_info.get('收件人')}")

    conn = get_db()
    cursor = conn.cursor()

    try:
        # 获取账号ID
        if direction == "发送":
            account_id = get_account_id(email_info['发件人'])
        else:
            # 接收邮件时,查找收件人中的第一个本地账号
            recipients = email_info['收件人'].split(',')
            account_id = None
            for recipient in recipients:
                recipient = recipient.strip()
                account_id = get_account_id(recipient)
                if account_id:
                    break

        # 获取服务器IP
        if not server_ip:
            server_ip = socket.gethostbyname(socket.gethostname())

        # 敏感词检测
        mail_content = f"{email_info['邮件主题']} {email_info['邮件正文']}"
        risk_level, matched_words, max_action = check_sensitive_words(mail_content)

        # 附件过滤检测
        attachment_risk = '无'
        attachment_matched = []
        attachment_action = None

        if email_info['是否包含附件']:
            # 解析附件信息
            attachments_list = []
            total_attachment_size = 0
            if email_info['附件列表']:
                try:
                    attachments_list = json.loads(email_info['附件列表'])
                    # 兼容新旧字段名
                    total_attachment_size = sum(att.get('附件大小', att.get('size', 0)) for att in attachments_list)
                    debug_logger.debug(f"[附件过滤] 附件列表: {attachments_list}")
                    debug_logger.debug(f"[附件过滤] 附件总大小: {total_attachment_size} 字节")
                except Exception as e:
                    debug_logger.debug(f"[附件过滤] 解析附件列表失败: {e}")
                    pass

            # 执行附件过滤检测
            attachment_risk, attachment_matched, attachment_action = check_attachment_filters(
                attachments_list,
                email_info['附件数量'],
                total_attachment_size, raw_email
            )

            # 合并附件过滤结果到敏感词检测结果
            if attachment_matched:
                debug_logger.debug(f"[邮件记录] 附件过滤匹配: {len(attachment_matched)}条规则")
                matched_words.extend(attachment_matched)

                # 更新最高风险等级
                risk_levels = {'无': 0, '低': 1, '中': 2, '高': 3, '严重': 4}
                if risk_levels.get(attachment_risk, 0) > risk_levels.get(risk_level, 0):
                    risk_level = attachment_risk

                # 更新最高处理动作
                actions = {'告警': 1, '审核': 2, '拦截': 3}
                if attachment_action and (not max_action or actions.get(attachment_action, 0) > actions.get(max_action, 0)):
                    max_action = attachment_action
            else:
                debug_logger.debug(f"[邮件记录] 未匹配到附件过滤规则")

        if route is not None:
            blocked = route.restricted
            reviews = route.reviews
        else:
            hit, _, name = check_blackwhitelist_rules(email_info['发件人'], email_info['收件人'], direction)
            blocked = [name] if hit else []
            reviews = []
        if blocked:
            matched_words.extend(dict(keyword=name, type='blackwhitelist',
                                      risk_level='高', action='拦截') for name in blocked)
            if risk_level != '严重':
                risk_level = '高'
            max_action = '拦截'
        if reviews:
            matched_words.extend(reviews)
            if max_action != '拦截':
                max_action = '审核'
            if risk_level == '无':
                risk_level = '低'
        # Rspamd marks suspicious mail (including DMARC quarantine)
        # before the mail filter. This flag can only add a hold, never waive one.
        if raw_email and Path('/run/mail-public').exists():
            headers = BytesParser(policy=default).parsebytes(raw_email, headersonly=True)
            if any(str(v).strip().lower() == 'yes' for v in headers.get_all('X-Spam', [])):
                matched_words.append(dict(keyword='Rspamd 隔离标记', type='scan', risk_level='高', action='审核'))
                if risk_level != '严重':
                    risk_level = '高'
                if max_action != '拦截':
                    max_action = '审核'
        # 附件规则的处理动作已并入 max_action。告警只记审查记录，不扣留邮件。
        should_block = max_action in ('审核', '拦截')
        send_status = '待发送' if should_block or awaiting_smtp else '成功'

        # 插入邮件记录
        sql = """
            INSERT INTO 邮件收发记录
            (账号id, 发件人, 收件人, 抄送人, 密送人, 邮件主题, 邮件大小, 附件数量, 附件列表,
             邮件方向, 传输协议, "服务器IP", "客户端IP", 发送状态, 是否包含附件,
             邮件正文, 邮件正文类型, 邮件头信息, 邮件原始内容, 邮件内容摘要, 风险等级)
            VALUES (%s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s)
        """

        # 确保所有字符串都是UTF-8编码
        values = (
            account_id,
            email_info['发件人'] or '',
            email_info['收件人'] if email_info['收件人'] else None,
            email_info['抄送人'] if email_info['抄送人'] else None,
            email_info['密送人'] if email_info['密送人'] else None,
            (email_info['邮件主题'] or '无主题')[:500],
            email_info['邮件大小'],
            email_info['附件数量'],
            email_info['附件列表'],
            direction,
            protocol,
            server_ip,
            client_ip,
            send_status,
            email_info['是否包含附件'],
            email_info['邮件正文'][:10000] if email_info['邮件正文'] else None,
            email_info['邮件正文类型'],
            email_info['邮件头信息'],
            email_info['邮件原始内容'] if email_info['邮件原始内容'] else None,
            email_info['邮件内容摘要'] if email_info['邮件内容摘要'] else None,
            risk_level
        )

        cursor.execute(sql + " RETURNING id", values)
        record_id = cursor.fetchone()[0]
        if matched_words:
            create_audit_record(cursor, record_id, matched_words, risk_level, max_action, email_info, raw_email, should_block)
        conn.commit()
        return record_id, should_block, matched_words
    except Exception:
        conn.rollback()
        raise
    finally:
        cursor.close()
        conn.close()

def smtp_envelope(email_info, arguments):
    if len(arguments) >= 2:
        # Postfix may invoke a separate pipe for each recipient. Headers can
        # contain different addresses and omit envelope-only Bcc recipients.
        sender = arguments[0]
        recipients = arguments[1:]
    else:
        sender = os.environ.get('SENDER')
        if sender is None:
            sender = getaddresses([email_info['发件人']])[0][1] if email_info['发件人'] else ''
        headers = [email_info.get(k) or '' for k in ('收件人', '抄送人', '密送人')]
        address_fields = [os.environ['RECIPIENT']] if os.environ.get('RECIPIENT') else headers
        recipients = [addr for _, addr in getaddresses(address_fields) if addr]
    if not recipients:
        raise ValueError("SMTP 信封没有收件人")
    return ('' if sender == '<>' else sender), list(dict.fromkeys(recipients))


def finish_smtp_record(record_id, error=None):
    # Postfix already knows the delivery outcome. Failure to update a log must
    # not enqueue another copy of a message accepted by the next queue.
    try:
        conn = get_db()
        try:
            with conn.cursor() as cursor:
                cursor.execute("UPDATE 邮件收发记录 SET 发送状态=%s, 失败原因=%s WHERE id=%s",
                               ('失败' if error else '成功', str(error) if error else None, record_id))
            conn.commit()
        finally:
            conn.close()
    except Exception as exc:
        report_pipe_error(f"无法更新邮件记录 {record_id}: {exc}")


def main_smtp_hook():
    record_id = None
    incoming = sys.argv[1] == 'inbound'
    direction = '接收' if incoming else '发送'
    raw_email = sys.stdin.buffer.read()
    try:
        email_info = extract_email_info(raw_email, direction)
        sender, recipients = smtp_envelope(email_info, sys.argv[2:])
        if len(recipients) != 1:
            raise ValueError('每次投递必须对应一个信封收件人')
        dest = recipients[0]
        email_info['发件人'], email_info['收件人'] = sender, dest
        with get_db() as db, db.cursor() as cursor:
            try:
                route = plan(cursor, sender, dest, incoming)
            except Denied as err:
                # Policy changed after RCPT. Preserve an audit entry without
                # generating backscatter to an unverified Internet sender.
                event(cursor, sender, dest, str(err))
                return
        record_id, held, _ = save_mail_record(
            email_info, direction=direction, protocol='SMTP', client_ip=os.environ.get('CLIENT_ADDRESS'),
            raw_email=raw_email, awaiting_smtp=True, route=route)
        if held:
            return
        try:
            deliver(sender, route, raw_email, record_id)
        except (Denied, Unconfirmed) as err:
            reason = str(err) if isinstance(err, Denied) else '未收到队列确认，请人工核对'
            finish_smtp_record(record_id, reason)
            if isinstance(err, Denied):
                with get_db() as db, db.cursor() as cursor:
                    event(cursor, sender, dest, reason, log_id=record_id)
            return
    except Exception as exc:
        if record_id is not None:
            finish_smtp_record(record_id, type(exc).__name__)
        debug_logger.exception("投递失败，等待 Postfix 重试")
        report_pipe_error(f"Temporary delivery failure ({type(exc).__name__})")
        sys.exit(75)
    finish_smtp_record(record_id)


def main_delivery_hook():
    """
    邮件投递钩子 (接收邮件)
    用法: 在Dovecot中配置为投递脚本
    """
    # 从stdin读取邮件内容
    raw_email = sys.stdin.buffer.read()

    # 获取收件人 (从环境变量或命令行参数)
    import os
    recipient = os.environ.get('RECIPIENT', sys.argv[1] if len(sys.argv) > 1 else '')
    client_ip = os.environ.get('CLIENT_ADDRESS', None)

    # 解析邮件
    email_info = extract_email_info(raw_email, direction="接收")

    # 如果环境变量中有收件人,覆盖解析的收件人
    if recipient:
        email_info['收件人'] = recipient

    # 保存记录
    record_id, should_block, matched_words = save_mail_record(email_info, direction="接收", protocol="LMTP", client_ip=client_ip, raw_email=raw_email)

    if should_block:
        bw_rules = [w for w in matched_words if w.get('type') == 'blackwhitelist']
        if bw_rules:
            print(f"[邮件拦截] 接收邮件被黑白名单拦截: {bw_rules[0].get('detail')}", file=sys.stderr)
        else:
            print(f"[邮件拦截] 接收邮件被拦截: 敏感词或附件过滤", file=sys.stderr)
        sys.exit(0)

    # 返回成功状态
    sys.exit(0)

if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "delivery"
    if mode in ("smtp", "inbound"):
        main_smtp_hook()
    elif mode == "delivery":
        main_delivery_hook()
    else:
        sys.exit("Usage: mail_hook.py [smtp|inbound|delivery]")
