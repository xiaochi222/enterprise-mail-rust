-- The mail role owns these tables. Run at bootstrap for new and existing volumes.
CREATE OR REPLACE VIEW delivery_accounts AS
 SELECT a.id, m.address, d.id AS domain_id,
        ARRAY(SELECT g.id FROM 用户组成员 gm JOIN 用户组对象 g ON g.id=gm.用户组id
              WHERE gm.邮箱账号id=a.id AND g.状态=1 ORDER BY g.id) AS groups
 FROM 邮箱账号凭证 a
 JOIN active_mailboxes m ON m.address=lower(a.邮箱地址)
 JOIN 企业域名 d ON lower(d.域名)=split_part(m.address,'@',2);

GRANT SELECT ON delivery_accounts, mail_domains, mail_groups, mail_aliases,
    域名控制规则, 域名列表, 用户组隔离规则, 域外发送权限, 强制抄送规则,
    附件规则, 邮件审核规则 TO mailhook;
GRANT SELECT (id, 邮件id, 操作类型, 发件人, 收件人), INSERT ON 邮件审计日志 TO mailhook;

-- Only a hold created by an explicit timed review rule may expire automatically.
ALTER TABLE 待审核邮件 ADD COLUMN IF NOT EXISTS 到期动作 text
    CHECK (到期动作 IN ('自动放行','自动拒绝'));
CREATE INDEX IF NOT EXISTS 待审核邮件_定时处理 ON 待审核邮件 (超时时间)
    WHERE 到期动作 IS NOT NULL AND 审核状态='待审核';
