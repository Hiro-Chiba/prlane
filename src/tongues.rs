//! What people write in other languages than English and Japanese when they
//! leave something for another pull request, and the words that take it back,
//! promise it, or say yes to it. No input or output here.
//!
//! The words come from review comments on public repositories. Nobody who grew
//! up with one of these languages has checked them.

use crate::promise::Voice;
use std::sync::LazyLock;

type Words = &'static [&'static str];

/// The words of one language. They are in small letters. A word that ends with
/// `*` stands for all that begin with it, and one that starts with it for all
/// that end so.
pub struct Tongue {
    /// Whether blanks part the words. Without them, a word is looked for
    /// anywhere, also within another.
    spaced: bool,
    /// Whether people often leave the accents out.
    plain: bool,
    /// What marks a comment.
    pub phrases: Words,
    /// Before the phrase, these take it back. Only words of `between` may
    /// stand in the way.
    no: Words,
    between: Words,
    /// The same, right behind it.
    no_behind: Words,
    /// In the same clause: it is there already.
    done: Words,
    /// Unless it says with one of these that it should have been, or will be.
    should: Words,
    /// "For the next PR, please..." is about how to do things. These alone stand
    /// before the phrase then, and a comma behind it.
    habit: Words,
    /// Right behind the phrase: it is about something else.
    about: Words,
    /// I will do it.
    will: Words,
    /// I ask you to, or tell how things are.
    not_i: Words,
    /// I may, which waits for an answer like a question does.
    may: Words,
    /// "If you like".
    offer: Words,
    or: Words,
    /// An answer is a yes when it has one of these, and of its other words all
    /// are in `small`.
    yes: Words,
    /// Words that add nothing of their own.
    small: Words,
    /// "But", and "here".
    but: Words,
    /// All of the list next to it is meant.
    pub all: Words,
    /// Only some of it.
    pub except: Words,
    pub headings: Words,
    pub nothing: Words,
}

/// Made once, and kept for as long as the program runs.
fn list(words: &'static str) -> Words {
    Vec::leak(words.split(", ").collect())
}

fn korean() -> Tongue {
    Tongue {
        spaced: false,
        plain: false,
        phrases: list(
            "새로운 PR로, 새 PR로, 별도 PR, 별도의 PR, 별개의 PR, 따로 PR, 다음 PR, 다음번 PR, \
             후속 PR, 추후 PR, 별도 이슈, 별도의 이슈, 따로 이슈, 후속 이슈, 이슈 파서, \
             이슈 만들, 이슈로 빼, 이슈로 등록, 이슈로 남, 추후 반영, 추후에 반영, 추후 수정, \
             추후에 수정, 나중에 수정, PR 범위 밖, PR 범위를 벗어, 이슈로 처리, 이슈로 진행, \
             이슈로 분리, 이슈로 만들, 이슈로 따, 이슈로 딸, 이슈로 별도, 다른 이슈로, \
             이슈로 올려",
        ),
        no: &[],
        between: &[],
        no_behind: list(
            "올리실, 올리신, 없이, 필요없, 필요는없, 필요가없, 말고, 아니라, 아니고, 하지않, \
             안해도, 않아도, 않으셔도, 불필요, 이안되, 못했, 못하, 미루지",
        ),
        done: list(
            "했습니다, 하였습니다, 했어요, 했는데, 했고, 했음, 올렸, 었습니다, 었어요, 었는데, \
             었고, 됐습니다, 됐어요, 되었습니다, 되었어요, 드렸, 해뒀, 해놨, 머지되, 머지됐, \
             합쳐, 완료, 옮겼, 뺐, 되어있, 돼있, 에있습니다, 에있어요, 분리했, 보통, 미리만들, \
             미리추가, 미리넣, 만들어두었, 만들어뒀",
        ),
        should: list("좋겠, 면좋, 부탁, 주세요, 주시, 바랍니다"),
        habit: &[],
        about: list(
            "되면, 하실, 가져, ci, 검사, 리뷰, 브랜치, 본문, 코멘트, 제목, 목록, 번호, 들, \
             부터, 이머지, 가머지, 머지, 을기다, 를기다, 기다, 참고, 을참고, 를참고, 와충돌, \
             과충돌, 와의, 과의, 보다, 될수, 시에, 시참고, 하실때, 할일이있지, 화면, 버튼, \
             기능, 작성자, 담당자, 생성이",
        ),
        will: list(
            "겠습니, 겠어요, 겠음, 게요, 께요, 게여, 예정, 하려고, 하려구, 계획, 할생각, \
             하도록하고, 할것, 따로대응, 대응예정",
        ),
        not_i: list(
            "좋겠, 있겠, 되겠, 알겠, 부탁, 주세요, 주시, 해주, 하시, 바랍니다, 사용, \
             필요합니다, 일까, 는안할, 은안할, 로안할, 서안할, 로안하겠, 서안하겠, 은안하겠, \
             는안하겠, 지않겠, 지않을",
        ),
        may: list("좋을, 좋겠, 같습니다, 같아요, 수있, 될까, 할까, 어떨까, 괜찮을, 가능"),
        offer: list("원하시면, 필요하면, 필요하시면, 괜찮으시면, 괜찮으면"),
        or: list("아니면, 혹은, 또는"),
        yes: list(
            "네, 넵, 넹, 예, 좋습니다, 좋아요, 좋네요, 좋을것같, 괜찮, 물론, 그렇게, 부탁, \
             상관없, 오케이, ㅇㅋ, 동의, 알겠습니다, 문제없, 됩니다, 가능합니다",
        ),
        small: list(
            "감사합니다, 감사해요, 부탁드립니다, 부탁드려요, 부탁드릴게요, 부탁합니다, \
             생각합니다, 생각해요, 확인했습니다, 좋습니다, 알겠습니다, 가능합니다, \
             상관없습니다, 문제없습니다, 괜찮습니다, 괜찮아요, 괜찮을, 해주세요, 하셔도, \
             하시면, 해주시면, 진행하시죠, 진행해, 진행, 그렇게, 말씀하신대로, 그럼, 저도, \
             것같습니다, 것같아요, 같습니다, 같아요, 좋을, 좋아요, 좋네요, 좋은, 방법, 됩니다, \
             될것, 돼요, 되요, 합니다, 할게요, 하겠습니다, 오케이, 물론이죠, 물론입니다, 물론, \
             동의합니다, 동의해요, 처리, 반영, 수정, 이부분은, 이부분, 해당부분은, 해보, 도록, \
             의견, 지적, 전부, 모두, 둘다, 위, 아래, 두가지는, 두가지, 내용은, 내용, 항목은, \
             항목, 해도, 하면, 해서, 으로, 에서, 때, 로, 에, 은, 는, 도, 요, 네, 넵, 넹, 예, \
             ㅎ, ㅋ, ㅇ, ㅠ, 할, 하, 것",
        ),
        but: list("이번, 여기, 다만, 하지만, 그런데, 근데, 지금, 아니, 않, 말고, 안됩"),
        all: list("모두, 전부, 둘다, 둘 다, 아래, 위의, 나머지, 다음 두, 다음 항목"),
        except: list("제외, 빼고, 외에"),
        headings: list("후속 작업, 추후 작업, 나중에 할 일, 추후 개선"),
        nothing: list("없음, 없습니다, 특이사항 없음"),
    }
}

fn chinese() -> Tongue {
    Tongue {
        spaced: false,
        plain: false,
        phrases: list(
            "以后再改, 以后再修, 以后再优化, 以后再补, 以后再处理, 以后再完善, 以后再调整, \
             后面再改, 后面再修, 后面再优化, 后面再补, 后面再处理, 后面再完善, 后面再调整, \
             后续再改, 后续再修, 后续再优化, 后续再补, 后续再处理, 后续再完善, 后续再调整, \
             之后再改, 之后再修, 之后再优化, 之后再补, 之后再处理, 之后再完善, 之后再调整, \
             另一个 PR 修, 另一个 PR 实现, 另一个 PR 处理, 另一个 PR 改, 另一个 PR 解决, \
             在新的 PR, 单独的 PR, 单独 PR, 单独提 PR, 单独提个 PR, 单独提一个 PR, 单独开 PR, \
             单独开个 PR, 另开 PR, 另开个 PR, 另开一个 PR, 另外开 PR, 另外的 PR, 另外提 PR, \
             另提 PR, 另起 PR, 在另一个 PR, 拆到另一个 PR, 拆分成另一个 PR, 下个 PR, \
             下一个 PR, 在后续 PR, 在后续的 PR, 后续 PR 中, 后续 PR 里, 后续 PR 再, \
             后续 PR 处理, 后续 PR 解决, 后续单独, 独立的 PR, 新开一个 PR, 不在这个 PR, \
             不在本 PR, 超出本 PR, 超出了本 PR, 超出这个 PR, 超出了这个 PR, 开个 issue, \
             开一个 issue, 提个 issue, 提一个 issue, 单独的 issue, 單獨的 PR, 單獨 PR, \
             另開 PR, 另開一個 PR, 下個 PR, 下一個 PR, 在另一個 PR, 在後續 PR, 後續 PR 中, \
             後續 PR 再, 開個 issue, 開一個 issue, 创建另一个 PR, 添加另一个 PR, 新建一个 PR, \
             后续再加, 后续再更改, 以后再加, 后面再加, 之后再加, 以后再说, 后面再说, 之后再说, \
             后续再说, 你可以后续, 我们后续, 放到另一个 PR, 放另一个 PR, 发起另一个 PR, \
             后续再扩展, 后续再研究, 后续再考虑, 后续再实现, 后续再支持, 后续再迭代, 后续再看",
        ),
        no: list(
            "不需要, 不用, 不要, 无需, 没有, 不必, 不想, 没必要, 無需, 沒有, 沒必要, 不会, \
             不會, 下次, 下回, 之前, 他们, 官方, 避免, 防止",
        ),
        between: &[],
        no_behind: list("不再需要, 不需要, 没必要, 没有必要, 沒必要"),
        done: list(
            "已, 改了, 做了, 修了, 修复了, 修復了, 解决了, 解決了, 合了, 掉了, 实现了, 實現了, \
             处理了, 處理了, 加了, 提了, 提过, 过了, 過了, 中有, 里有, 裡有, 里面有, 有了, \
             中给出, 里看, 里没有, 里的, 的改动, 的修复, 的修改",
        ),
        should: list("就好了, 可以了, 就行了, 吧, 已知, 建议, 建議"),
        habit: &[],
        about: list("#, http, 了, 合入, 合并后, 冲突, 衝突, 重复, 出现, 里提, 中提, 里说, 中说"),
        will: list(
            "我先, 应该会, 想放, 回头, 我会, 我會, 我来, 我來, 我再, 我去, 我后, 我之后, 会在, \
             會在, 将, 將, 打算, 计划, 準備, 准备, 考虑, 留给, 留到, 处理, 處理, 修, 改, 做, \
             解决, 解決, 优化, 補, 补, 加, 实现, 提交, 调整, 完善, 跟进, 支持, 重构, 整理, \
             更新, 跟踪, 跟蹤, 记录, 完成, 修复",
        ),
        not_i: list(
            "请, 請, 麻烦, 麻煩, 你, 您, 最好, 用到, 需要, 作者, 不打算, 不准备, 不準備, 同事",
        ),
        may: list("可以, 应该, 應該, 觉得, 覺得, 建议, 感觉, 或许, 也许, 能否, 可能"),
        offer: list("如果, 如需, 若"),
        or: list("还是, 還是, 或者"),
        yes: list("好, 可以, 行, 没问题, 沒問題, 嗯, 同意, 没关系, 当然, 赞同, ok"),
        small: list(
            "没问题, 沒問題, 没关系, 可以, 谢谢, 謝謝, 感谢, 辛苦, 这样, 這樣, 当然, 同意, \
             赞同, 处理, 處理, 解决, 优化, 修改, 先, 就, 那, 按, 单独, 觉得, 大佬, 收到, 以上, \
             以下, 两个, 这些, 这, 都, 再, 在, 提, 来, 做, 改, 修, 好, 行, 嗯, 的, 吧, 呀, 啊, \
             哈, 了, 你, 我, 也, 会, 中, 里, ok",
        ),
        but: list("但, 不过, 不過, 这个pr, 這個pr, 本pr, 这里, 這裡, 一起, 不, 现在"),
        all: list("都, 以上, 以下, 其余, 剩下, 这些, 這些, 这两, 這兩"),
        except: list("除了, 除外"),
        headings: list("后续工作, 后续优化, 後續工作"),
        nothing: list("无, 無, 没有, 暂无"),
    }
}

fn portuguese() -> Tongue {
    Tongue {
        spaced: true,
        plain: true,
        phrases: list(
            "fora do escopo deste PR, fora do escopo desse PR, fora do escopo desta PR, \
             fora do escopo dessa PR, fora do escopo do PR, fora do escopo da PR, \
             foge ao escopo, foge do escopo, em um novo PR, num novo PR, em uma nova PR, \
             numa nova PR, PR separado, PR separada, PRs separados, PRs separadas, próximo PR, \
             próxima PR, em outro PR, em outra PR, num outro PR, numa outra PR, noutro PR, \
             noutra PR, para outro PR, para outra PR, PR futuro, PR futura, futuro PR, \
             futura PR, PR à parte, em outro pull request, pull request separado, \
             próximo pull request, issue separada, outra issue, abrir uma issue, \
             abre uma issue, abra uma issue, abro uma issue, criar uma issue, cria uma issue, \
             crio uma issue, criar um card, abrir outro PR, abrir outra PR, abrir um outro PR, \
             abro um outro PR, abro outro PR, criar outro PR, faço uma nova PR, \
             faço um novo PR, abrir uma nova PR, abrir um novo PR, abre outro PR, \
             abre outra PR, abra outro PR, abra outra PR",
        ),
        no: list("não, nao, sem, nenhum, nenhuma, nem, invés, vez, nunca, jamais"),
        between: list(
            "precisa, preciso, precisamos, necessário, vejo, necessidade, abrir, abra, criar, \
             crie, fazer, faça, é, de, um, uma, em, num, numa, para, ser, mais, outro, outra, \
             isso, isto, deixa, deixe",
        ),
        no_behind: list("não é necess*, não precisa, não é preciso, desnecess*"),
        done: list(
            "sido, feito, feita, feitos, feitas, fiz, fizemos, resolvi, resolvido, resolvida, \
             corrigi, corrigido, corrigida, arrumei, arrumamos, arrumado, ajustei, ajustado, \
             ajustada, alterei, adicionei, adicionado, adicionada, criei, criado, criada, \
             abri, aberto, aberta, subi, mandei, enviei, implementei, implementado, \
             implementada, movi, movido, movida, removi, removido, foi, foram, está, estão, \
             já existe, mergeado, mergeada, entrou, comentei, adicionados, adicionadas, \
             ajustados, ajustadas, corrigidos, corrigidas, criados, criadas, resolvidos, \
             resolvidas, movidos, movidas, removida, removidos, removidas, incluído, incluída, \
             como em, antes de, aguardo, aguardando, obrigado pel*, obrigada pel*, separei, \
             preparei, comparei, retirei, tirei, virei, mandar o, enviar o, encaminhar, \
             alguma dúvida",
        ),
        should: list(
            "ser, será, serão, deveria, deve, pode, poderia, podia, precisa, seria, vai, vão, \
             vou, irá, favor, acho, talvez, melhor, fica, fora",
        ),
        habit: list("para o, para a, para os, para as, no"),
        about: list("foi, já, já foi, que criei, que abri, está, aberto, aberta"),
        will: list(
            "combinamos, vá, vou, irei, vamos, iremos, farei, faremos, faço, corrijo, \
             corrigirei, arrumo, arrumarei, ajusto, ajustarei, altero, mudo, abro, abrirei, \
             crio, criarei, coloco, colocarei, mando, mandarei, subo, subirei, trato, \
             tratarei, resolvo, resolverei, adiciono, adicionarei, removo, implemento, \
             implementarei, incluo, deixo, deixarei, deixar, será, serão, vai, vão, entra, \
             entrará, fica, ficará, ficam, pretendo, quero, planejo, ajustes, correção, *arei, \
             *erei, *irei",
        ),
        not_i: list(
            "você, vc, favor, faça, faz, abra, abre, crie, cria, coloca, coloque, usar, usado, \
             usada, precisar, depende, se atentar, ele vai, ela vai, eles vão, elas vão",
        ),
        may: list(
            "posso, podemos, pode, poderia, podia, podíamos, acho, sugiro, sugestão, talvez, \
             melhor, seria, prefere, prefiro, que tal, deveria",
        ),
        offer: list("se quiser, se preferir, se achar, caso queira, se você, se for"),
        or: list("ou"),
        yes: list(
            "sim, pode, claro, beleza, blz, ok, okay, perfeito, perfeita, ótimo, tranquilo, \
             concordo, boa, bora, show, fechado, certo, combinado, sem problema, \
             sem problemas, tudo bem, de acordo, por mim",
        ),
        small: list(
            "obrigado, obrigada, valeu, vlw, ser, sim, assim, bem, tudo, por, mim, sem, \
             problema, problemas, de, acordo, fazer, seguir, mandar, ver, ideia, é, isso, \
             está, tá, então, com, certeza, melhor, mesmo, em, num, numa, um, uma, no, na, \
             para, pra, o, a, os, as, e, eu, vou, farei, faço, corrijo, resolvo, corrigir, \
             resolver, ajustar, arrumar, tratar, esses, esse, estes, este, dois, duas, itens, \
             item, pontos, ponto, todos, todas, ambos, ambas, acima, abaixo, podem, ir, ficar, \
             ficam, ok, muito, ótima, bom",
        ),
        but: list("mas, porém, aqui, neste, nesse, nesta, nessa, agora, não, só"),
        all: list("todos, todas, ambos, ambas, esses, estes, acima, abaixo, o resto"),
        except: list("exceto, menos, além de"),
        headings: list("para depois, trabalhos futuros"),
        nothing: list("nada, nenhum, nenhuma"),
    }
}

fn spanish() -> Tongue {
    Tongue {
        spaced: true,
        plain: true,
        phrases: list(
            "en un nuevo PR, en una nueva PR, PR aparte, PR separado, PR separada, \
             PRs separados, PRs separadas, PR diferente, PR distinto, PR distinta, \
             siguiente PR, próximo PR, próxima PR, en otro PR, en otra PR, para otro PR, \
             para otra PR, a otro PR, a otra PR, PR futuro, PR futura, futuro PR, futura PR, \
             en otro pull request, pull request aparte, próximo pull request, issue aparte, \
             issue separado, issue por separado, abrir un issue, abrir una issue, \
             abro un issue, abro una issue, crear un issue, crear una issue, creo un issue, \
             fuera del alcance de este PR, fuera del alcance del PR, fuera del scope, \
             ver más adelante, esto más adelante, mejora más adelante, abrir otro PR, \
             abrir otra PR, hacer otro PR, hacer otra PR, añadirlo más adelante, \
             hacerlo más adelante, para más adelante, más adelante podemos, \
             considerar más adelante, más adelante lo, abre otro PR, abre otra PR",
        ),
        no: list("no, sin, ningún, ninguna, ni, tampoco, nunca, jamás"),
        between: list(
            "hace, falta, necesita, necesito, necesario, es, está, abrir, abras, crear, hacer, \
             un, una, en, para, de, otro, otra, más, ser, vi, veo, innecesario, lo, la, los, \
             las, dejes, hagas",
        ),
        no_behind: list("no es necesari*, no hace falta, innecesari*"),
        done: list(
            "sido, hecho, hecha, hechos, hechas, hice, hicimos, corregí, corregi, corregido, \
             corregida, arreglé, arreglado, arreglada, agregué, agregue, agregado, agregada, \
             añadí, añadido, añadida, cambié, creé, creado, creada, abrí, abierto, abierta, \
             subí, subido, moví, movido, movida, implementado, implementada, resuelto, \
             resuelta, levantado, fue, fueron, fuye, removida, removido, está, están, \
             mergeado, mergeada, puse, trabajando, incluido, incluida, antes del, antes de la, \
             gracias por, implementé, implemente, quería, queria, solucionó, soluciono, \
             solucioné, solucionado, separé, preparé, comparé, retiré, tiré, miré, no dudes, \
             alguna duda",
        ),
        should: list(
            "ser, será, debería, deberían, debe, puede, podría, podrían, podemos, va, van, \
             voy, mejor, creo, quizás, favor, queda, quedará, sería, fuera",
        ),
        habit: list("para el, para la, en el, en la"),
        about: list("ya, fue, que abrí, que hice, está, aún sin, abierto, abierta"),
        will: list(
            "voy, vamos, haré, hare, haremos, hago, hacemos, corrijo, corregiré, corregimos, \
             arreglo, arreglaré, abro, abriré, crearé, creare, cambio, cambiaré, agrego, \
             agregaré, agregare, añado, añadiré, dejo, dejaré, dejamos, subo, subiré, muevo, \
             moveré, saco, sacaré, quito, incluyo, incluiré, implementaré, resolveré, \
             resuelvo, encargo, encargaré, trataré, queda, quedará, quedan, será, serán, va, \
             irá, irán, sigue, quiero, pienso, prefiero, creo un, correcciones, déjame, \
             dejame, permíteme, *aré, *eré, *iré, *aremos, *eremos, *iremos, borramos, iterará",
        ),
        not_i: list(
            "favor, haz, hazlo, haga, abre, crea, ponlo, muévelo, podés, puedes, podrías, \
             usar, usará, usa, necesita, depende, debes, tienes, tenés, *arás",
        ),
        may: list(
            "puedo, podemos, puede, podría, podríamos, debería, deberíamos, creo que, sugiero, \
             propongo, quizás, tal vez, mejor, sería, habría, prefieres, prefieren, te parece",
        ),
        offer: list(
            "si quieres, si querés, si prefieres, si preferís, si te parece, si gustas, \
             si hace falta, si es necesario",
        ),
        or: list("o"),
        yes: list(
            "sí, si, dale, claro, vale, ok, okay, perfecto, adelante, genial, bueno, seguro, \
             correcto, acuerdo, sin problema, sin problemas, me parece, está bien, por mí",
        ),
        small: list(
            "gracias, sí, si, sin, problema, problemas, de, acuerdo, me, te, parece, bien, \
             está, esta, por, mí, mi, así, buena, idea, muy, lo, es, y, mejor, en, un, una, \
             el, la, los, las, para, que, hazlo, hacerlo, podemos, hago, haré, corrijo, \
             arreglo, voy, a, corregir, arreglar, cambiar, estos, esos, ambos, todos, dos, \
             puntos, pueden, ir, ambas, todo, ok, super",
        ),
        but: list("pero, aquí, acá, este, ahora, no, aunque, sólo, solo, mismo"),
        all: list("todos, todas, ambos, ambas, estos, esos, el resto, lo siguiente"),
        except: list("excepto, salvo, menos"),
        headings: list("para después, para más adelante"),
        nothing: list("nada, ninguno, ninguna"),
    }
}

fn french() -> Tongue {
    Tongue {
        spaced: true,
        plain: false,
        phrases: list(
            "hors scope de la PR, hors scope de cette PR, hors du scope de cette PR, \
             pas le scope de cette PR, hors périmètre de la PR, hors périmètre de cette PR, \
             hors du périmètre de cette PR, dans une nouvelle PR, PR séparée, PR séparé, \
             PRs séparées, PR dédiée, PR dédié, PR distincte, PR à part, une autre PR, \
             d'autres PR, une autre pull request, pull request séparée, prochaine PR, \
             prochain PR, PR suivante, futur PR, ouvrir une issue, ouvre une issue, \
             ouvrirai une issue, créer une issue, crée une issue, créerai une issue, \
             issue dédiée, issue séparée, créer un ticket, crée un ticket, ouvrir un ticket, \
             ticket dédié, ça plus tard, cela plus tard, pour plus tard, voir plus tard, \
             faire plus tard, ajouter plus tard, point plus tard, faire une nouvelle PR, \
             ouvrir une nouvelle PR",
        ),
        no: list("pas, sans, aucune, aucun, ni, jamais, rien"),
        between: list(
            "besoin, nécessaire, de, d, faire, ouvrir, créer, une, un, dans, en, la, autre, \
             nouvelle, utile, obligé, vraiment, forcément",
        ),
        no_behind: list("n est pas n*, pas n*, inutile"),
        done: list(
            "fait, faite, faites, corrigé, corrigée, corrigés, ouvert, ouverte, créé, créée, \
             ajouté, ajoutée, porté, portée, repris, reprise, déplacé, déplacée, complétée, \
             complété, séparée, mergé, mergée, inclus, incluse, remplacée, remplacé, \
             recommencé, était, été, j ai, a été, ont été, rajouté, rajoutée, rajoutés, \
             découvert, merci pour, dépend d, dépendent d, avant la, avant d, préféré",
        ),
        should: list(
            "se fait, se fera, sera, seront, être, serait, devrait, devraient, peut, pourra, \
             pourrait, faudrait, faudra, faut, vais, va, ferai, mieux, je le fait, je fait, \
             aurait, hors, à faire, devra, devront, etre",
        ),
        habit: list("pour la, pour ta, pour les"),
        about: list("est ouverte, est déjà, déjà, a été, que j ai"),
        will: list(
            "je, j, on va, on fera, on fait, on le fera, nous ferons, nous allons, sera, \
             seront, viendra, viendront, reviendra, ira, iront, vient, suivra, arrive, \
             à venir, regardera, verra, *erai, *irai, *drai, *erons, *drons, ma prochaine",
        ),
        not_i: list(
            "tu, vous, merci de, utilise, utilisé, utilisée, dépend, besoin de, attends, \
             servira",
        ),
        may: list(
            "je pense, je propose, je peux, je suggère, je trouve, je crois, je préfère, \
             je préférerais, je vois, pourrait, pourrais, peut, peux, devrait, faudrait, \
             mieux, serait, éventuellement, on pourrait",
        ),
        offer: list("si tu, si vous, si ça, si ca, si besoin, si nécessaire, si c est"),
        or: list("ou"),
        yes: list(
            "oui, ok, okay, d accord, ça marche, ca marche, vas y, parfait, bien sûr, \
             carrément, yep, ouais, top, nickel, pas de souci, pas de soucis, pas de problème, \
             ça me va, ca me va, bonne idée, avec plaisir, super",
        ),
        small: list(
            "merci, beaucoup, d, accord, ça, ca, marche, me, va, vas, y, bien, sûr, pas, de, \
             souci, soucis, problème, bonne, idée, avec, plaisir, pour, moi, très, fais, \
             comme, tu, veux, c, est, mieux, aussi, je, dans, une, un, la, le, les, à, et, on, \
             peut, faire, ferai, corriger, corrige, corrigerai, ces, deux, points, tous, \
             toutes, tout, ok, oui, l, j, vais, fait",
        ),
        but: list("mais, ici, cette, maintenant, non, par contre, plutôt, seulement, juste"),
        all: list("tous, toutes, ces, les deux, le reste, ci dessous, ci dessus"),
        except: list("sauf, hormis, à part"),
        headings: list("pour plus tard, à faire plus tard"),
        nothing: list("rien, aucun, aucune"),
    }
}

fn german() -> Tongue {
    Tongue {
        spaced: true,
        plain: false,
        phrases: list(
            "in einem neuen PR, separaten PR, separater PR, separates PR, gesonderten PR, \
             eigenen PR, eigener PR, in einem anderen PR, in einen anderen PR, nächsten PR, \
             extra PR, weiteren PR, späteren PR, Folge-PR, separaten Pull Request, \
             eigenen Pull Request, nächsten Pull Request, separates Issue, separaten Issue, \
             eigenes Issue, neues Issue, Issue aufmachen, Issue erstellen, Issue anlegen, \
             Issue dafür, Ticket aufmachen, Ticket anlegen, Ticket erstellen, eigenes Ticket, \
             nicht Teil dieses PR, nicht in diesem PR, später mal, später machen, für später, \
             später beheben, später behoben, später erledigen, später aufräumen, \
             später nachliefern, später anpassen, später ersetzen, später ersetzt",
        ),
        no: list(
            "bis, kein, keine, keinen, keinem, ohne, nicht, nie, meine, meinen, meinem, deine, \
             deinen, deinem, seine, seinen, seinem, unsere, unseren",
        ),
        between: list(
            "zum, zur, extra, separaten, separater, eigenen, eigener, weiteren, neuen, in, im, \
             einem, einen, ein, unbedingt, für",
        ),
        no_behind: list(
            "bedenken, beachten, nicht n*, ist nicht n*, wäre nicht n*, unnötig, nötig",
        ),
        done: list(
            "habe, hab, habs, haben, hatte, hatten, erledigt, gemacht, behoben, gefixt, \
             gefixed, aufgemacht, erstellt, korrigiert, umgesetzt, liegt, befindet, war, \
             waren, wurde, wurden, steht, gemerged, gemergt, enthalten, drin, scheiterten, \
             statt, anstatt, danke für, vor dem, hängt von, eingereicht",
        ),
        should: list(
            "das wir, dass, werden, wird, werde, sollte, sollten, soll, muss, könnte, könnten, \
             können, kann, würde, würden, wäre, bitte, gerne, gern, hätte, hätten, lieber, \
             besser, dabei",
        ),
        habit: list("für den, für die, beim, bei der"),
        about: list("ist schon, ist bereits, ist offen, wurde, den ich"),
        will: list(
            "ich, wir, wird, werden, werde, kommt, kommen, folgt, folgen, mache, mach, \
             passiert, ausgelagert, auslagern, nachziehen, muss",
        ),
        not_i: list(
            "du, ihr, bitte, kannst, könntest, mach doch, verwendet, benutzt, gebraucht, \
             warte, beachte, beachten, bedenken",
        ),
        may: list(
            "sollte, sollten, könnte, könnten, kann, können, denke, finde, glaube, schlage, \
             vielleicht, besser, soll, sollen, wäre, eventuell, vorschlagen",
        ),
        offer: list("wenn du, wenn ihr, falls, wenn gewünscht, wenn nötig, bei bedarf"),
        or: list("oder"),
        yes: list(
            "ja, jo, jap, jup, klar, ok, okay, gerne, gern, passt, perfekt, super, \
             einverstanden, gut, alles klar, kein problem, in ordnung, natürlich, sicher, \
             von mir aus, mach das",
        ),
        small: list(
            "danke, ja, klar, alles, kein, problem, in, ordnung, von, mir, aus, mach, das, so, \
             für, mich, klingt, ist, auch, idee, gute, finde, ich, gerne, gern, gut, sehr, \
             bitte, dann, machen, wir, es, einem, einen, ein, im, den, die, der, und, können, \
             kann, beide, diese, alle, punkte, zwei, ok, mache, werde, fixe, korrigiere, \
             fixen, korrigieren, völlig, absolut",
        ),
        but: list("aber, hier, diesem, jetzt, nicht, nein, jedoch, lieber, nur, allerdings"),
        all: list("alle, beide, diese, folgende, die folgenden, der rest, den rest"),
        except: list("außer, bis auf"),
        headings: list("für später, folgearbeiten"),
        nothing: list("nichts, keine, keins"),
    }
}

fn russian() -> Tongue {
    Tongue {
        spaced: true,
        plain: false,
        phrases: list(
            "не в этом PR, не в этом ПР, отдельном PR, отдельный PR, отдельным PR, \
             отдельном ПР, отдельный ПР, отдельным ПР, отдельном МР, отдельный МР, \
             отдельным МР, отдельном пулл реквест, отдельный пулл реквест, \
             отдельным пулл реквест, отдельном пул реквест, отдельный пул реквест, \
             отдельным пул реквест, отдельном реквест, отдельным реквест, следующем PR, \
             следующим PR, следующий PR, следующем ПР, следующим ПР, следующем пулл реквест, \
             следующем пул реквест, другом PR, другим PR, другом ПР, новом PR, \
             отдельную задачу, отдельной задачей, отдельной задаче, отдельный issue, \
             отдельном issue, отдельное issue, заведи задачу, заведу задачу, завести задачу, \
             сделаю позже, сделаем позже, поправлю позже, поправлю потом, исправлю позже, \
             исправлю потом, не в рамках этого PR, вне рамок этого PR, за рамками этого PR, \
             вне рамок PR, позже сделаю, позже сделаем, позже поправлю, позже исправлю, \
             позже добавлю, добавлю позже, внесу позже, доделаю позже, перепишем позже, \
             перепишу позже, потом поправлю, потом исправлю, потом добавлю, потом сделаю, \
             добавлю потом, закину его отдельно, отдельно решать, позже отдельно, \
             позже нужно будет",
        ),
        no: list("ревью, проблема, причина, не, без, нет, ни"),
        between: list(
            "нужен, нужна, нужно, надо, стоит, хочу, хочется, буду, будет, стал, стала, делай, \
             делать, открывай, открывать, создавай, создавать, заводи, заводить, заводил, \
             выноси, выносить, в, на, это, обязательно, требуется, смысла, вижу, для, под",
        ),
        no_behind: list(
            "в этой ветке, в этом pr, в этом пр, не нуж*, не надо, не стоит, не требу*, \
             не обязательн*, не заводи*, не открыва*, не имеет, излишн*, ни к чему",
        ),
        done: list(
            "сделал, сделала, сделали, сделано, сделана, сделаны, доделал, доделала, исправил, \
             исправила, исправили, исправлено, исправлена, исправлены, поправил, поправила, \
             поправлено, починил, починила, пофиксил, пофиксила, пофикшено, пофикшены, \
             добавил, добавила, добавлено, добавлена, вынес, вынесла, вынесли, вынесено, \
             вынесен, вынесена, перенес, перенесла, перенесено, завел, завела, заведен, \
             создал, создала, создан, создана, открыл, открыла, открыт, реализовано, \
             реализован, реализована, удалил, удалила, удалено, пропустил, отвечал, писал, \
             писала, обсуждали, влит, влито, смержен, есть, был, была, было, были, см, смотри, \
             лежит, дописал, дописала, смержил, смержила, спасибо за, зависит от",
        ),
        should: list(
            "б, надо, нужно, стоило, стоит, следует, лучше, бы, можно, можешь, давай, давайте, \
             предлагаю, должно, должен, хорошо, будет, будут, быть, если",
        ),
        habit: list("на"),
        about: list("уже есть, уже откры*, пока не, смерж*, ждет, проверил*, ревью"),
        will: list(
            "сделаю, сделаем, доделаю, переделаю, добавлю, добавим, поправлю, поправим, \
             исправлю, исправим, починю, починим, пофикшу, вынесу, вынесем, перенесу, внесу, \
             разнесу, заведу, заведем, открою, создам, займусь, займемся, отрефакторю, \
             отрефачу, оформлю, подправлю, посмотрю, уберу, обновлю, напишу, реализую, \
             вернусь, вернемся, учту, перепишу, удалю, докину, закину, залью, запилю, запилим, \
             пришлю, отправлю, попробую, переименую, доработаю, доработаем, дополню, выделю, \
             отложу, оставлю, заменю, решу, решим, объединю, разберусь, хочу, собираюсь, \
             планирую, буду, будем, будет, будут, выйдет, пойдет, поеду, фикс, туду, ставлю, \
             поставлю, завожу, предложу, предложим, полечим, дополним, допилю, выложу, проверю",
        ),
        not_i: list(
            "сделай*, вынеси*, перенеси*, добавь*, исправь*, поправь*, заведи*, открой*, \
             создай*, можешь, можете, пожалуйста, плиз, использ*, пригод*, понадоб*, жду, \
             зависит, лучше, ты, вы",
        ),
        may: list(
            "можно, могу, можем, может, думаю, предлагаю, кажется, наверное, стоит, лучше, бы, \
             давай, давайте, надо, нужно",
        ),
        offer: list("если"),
        or: list("или"),
        yes: list(
            "да, ага, угу, ок, окей, ok, хорошо, конечно, можно, давай, давайте, норм, \
             нормально, согласен, согласна, отлично, супер, пойдет, ладно, договорились, \
             принято, не против, без проблем, добро, го",
        ),
        small: list(
            "спасибо, да, так, и, тогда, я, не, против, без, проблем, пусть, это, в, вполне, \
             ну, большое, за, сделаем, сделай, звучит, план, с, этим, отдельно, ок, понял, \
             поняла, принял, приняла, сделаю, поправлю, исправлю, добавлю, уже, будет, можно, \
             оба, все, эти, два, пункта, пункты, замечания, мелочи, тоже, по, замечание, \
             хорошо, на, для, этого, делай",
        ),
        but: list("но, однако, здесь, тут, сейчас, этом, лучше, сразу, нет, только"),
        all: list("все, оба, обе, эти, остальное, остальные, следующее, следующие, ниже"),
        except: list("кроме"),
        headings: list("на потом, на будущее"),
        nothing: list("нет, ничего"),
    }
}

/// A bit for each, in this order.
pub static ALL: LazyLock<[Tongue; 7]> = LazyLock::new(|| {
    [
        korean(),
        chinese(),
        portuguese(),
        spanish(),
        french(),
        german(),
        russian(),
    ]
});

/// The languages that a phrase belongs to, a bit for each of `ALL`. None for
/// English, Japanese, and what somebody added.
pub type Tongues = u8;
const KO: Tongues = 1;
const ZH: Tongues = 1 << 1;
const PT: Tongues = 1 << 2;
const DE: Tongues = 1 << 5;
const RU: Tongues = 1 << 6;
/// How much of a clause in a language without blanks belongs to the phrase.
const NEAR: usize = 8;
/// "已经合到另一个 PR": how close it has to be.
const ALREADY: usize = 5;
/// As far as anybody looks for a verb.
pub const FAR: usize = 200;

fn each(tongues: Tongues) -> impl Iterator<Item = &'static Tongue> {
    let all = ALL.iter().enumerate();
    all.filter(move |(n, _)| tongues & 1 << n != 0)
        .map(|(_, t)| t)
}

/// The language of a sentence around an English phrase, as in "сделаю в
/// separate PR", where the letters tell. English, Spanish, and the others that
/// share their letters cannot be told apart.
pub fn by_letters(sentence: &[char]) -> Tongues {
    let any = |f: fn(char) -> bool| sentence.iter().any(|c| f(*c));
    if any(|c| matches!(c, '\u{AC00}'..='\u{D7A3}')) {
        return KO;
    }
    if any(|c| matches!(c, '\u{3040}'..='\u{30FF}')) {
        return 0;
    }
    // Japanese without any kana hardly ever has these.
    if any(|c| "这那们吗還我你吧呢没为个处对开".contains(c)) {
        return ZH;
    }
    if any(|c| matches!(c, 'А'..='я')) {
        return RU;
    }
    0
}

/// Phrases that begin so say where it does not belong, or ask for an issue. What
/// else the clause tells is not about them.
const NOT_DONE: &str = "不, 超, fora, foge, fuera, hors, pas, nicht, не, вне, за, pr 범위, \
    abrir, crear, criar, ouvrir, créer";

/// The words of a text in small letters, with a blank on each side.
fn words(text: &str) -> String {
    let mut out = String::from(" ");
    for c in text.chars().flat_map(char::to_lowercase) {
        if matches!(c, '\u{300}'..='\u{36F}') {
            // An accent that follows its letter.
        } else if c.is_alphanumeric() {
            out.push(if c == 'ё' { 'е' } else { c });
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// The same for a language without blanks.
fn flat(text: &str) -> String {
    let small = text.chars().flat_map(char::to_lowercase);
    small.filter(|c| !c.is_whitespace()).collect()
}

/// What stands around a phrase in one clause.
struct Clause {
    before: String,
    behind: String,
    /// All of it, with the phrase.
    whole: String,
}

/// A line that ends with one of these goes on in the next.
const GOES_ON: &str = "\
    em, um, uma, novo, nova, outro, outra, próximo, próxima, para, da, en, un, una, nuevo, \
    nueva, otro, otra, siguiente, del, el, la, dans, une, autre, prochaine, nouvelle, de, \
    im, dem, den, einem, einen, ein, eine, separaten, separater, separates, eigenen, \
    eigener, eigenes, nächsten, anderen, neuen, nicht, в, не, отдельном, отдельным, \
    отдельный, отдельную, следующем, следующим, другом, новом, этом";

pub fn line_goes_on(last_word: &str) -> bool {
    GOES_ON.split(", ").any(|w| w == last_word)
}

const ENDS: &str = ",;:()、，；：（）—–。！？!?\n";

fn is_wide(c: char) -> bool {
    matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}')
}

/// Where a clause ends. "v1.2" has no end, and neither has "10:30".
fn first_end(text: &str) -> usize {
    let mut all = text.char_indices().peekable();
    while let Some((i, c)) = all.next() {
        let next = all.peek().is_none_or(|(_, n)| n.is_whitespace());
        // People leave out the blank between letters that need none.
        let wide = all.peek().is_some_and(|(_, n)| is_wide(*n));
        if ENDS.contains(c) && (next || wide || !c.is_ascii() || "()".contains(c))
            || c == '.' && next
        {
            return i;
        }
    }
    text.len()
}

/// The last clause of a text, and what stands before it.
fn last_clause(text: &str) -> (&str, &str) {
    let mut from = 0;
    loop {
        let end = from + first_end(&text[from..]);
        match text[end..].chars().next() {
            Some(c) if end + c.len_utf8() <= text.len() => from = end + c.len_utf8(),
            _ => return (&text[..from], &text[from..]),
        }
    }
}

/// Whether a comma or a bracket parts the phrase from more of its sentence.
fn goes_on(behind: &str) -> bool {
    let rest = behind.trim_start().strip_prefix([',', ')', '）', '，']);
    rest.is_some_and(|r| r.trim_start().starts_with(char::is_alphabetic))
}

/// The clause before the last one.
fn clause_before(text: &str) -> &str {
    let (rest, _) = last_clause(text);
    last_clause(rest.trim_end_matches(|c| ENDS.contains(c) || c == ' ')).1
}

impl Tongue {
    fn read(&self, text: &str) -> String {
        if self.spaced { words(text) } else { flat(text) }
    }

    fn clause(&self, before: &str, phrase: &str, behind: &str) -> Clause {
        let (_, before) = last_clause(before);
        let behind = &behind[..first_end(behind)];
        Clause {
            before: self.read(before),
            behind: self.read(behind),
            whole: self.read(&format!("{before}{phrase}{behind}")),
        }
    }

    /// A word as people write it who leave the accents out. Not where that is
    /// another word: "esta" is "this", and "cambie" asks for what "cambié" did.
    fn without_accents(&self, word: &str) -> Option<String> {
        let may = self.plain && !word.is_ascii() && !word.ends_with('é') && word != "está";
        may.then(|| word.chars().map(crate::later::without_accent).collect())
    }

    /// Where a word stands, and where it ends.
    fn place(&self, text: &str, word: &str) -> Option<(usize, usize)> {
        let plain = || self.place_of(text, &self.without_accents(word)?);
        self.place_of(text, word).or_else(plain)
    }

    fn place_of(&self, text: &str, word: &str) -> Option<(usize, usize)> {
        if !self.spaced {
            return text.find(word).map(|at| (at, at + word.len()));
        }
        if let Some(end) = word.strip_prefix('*') {
            let found = text.match_indices(end).map(|(at, _)| at + end.len());
            let to = found.into_iter().find(|to| text[*to..].starts_with(' '))?;
            let from = text[..to].rfind(' ').map_or(0, |at| at + 1);
            return Some((from, to));
        }
        let (word, open) = match word.strip_suffix('*') {
            Some(w) => (w, true),
            None => (word, false),
        };
        let found = text.match_indices(word).find(|(at, _)| {
            text[..*at].ends_with(' ') && (open || text[at + word.len()..].starts_with(' '))
        });
        found.map(|(at, _)| (at, at + word.len()))
    }

    fn has(&self, text: &str, all: &[&str]) -> bool {
        all.iter().any(|w| self.place(text, w).is_some())
    }

    fn starts(&self, text: &str, all: &[&str]) -> bool {
        let from = usize::from(self.spaced);
        all.iter()
            .any(|w| self.place(text, w).is_some_and(|p| p.0 == from))
    }

    /// Whether a text of small words says no. "Pas de problème" has a "no" of
    /// its own, and "pas d'accord" is one.
    fn denies(&self, text: &str) -> bool {
        let mut text = text.to_owned();
        for w in self.yes.iter().filter(|w| w.contains(' ')) {
            while let Some((from, to)) = self.place(&text, w) {
                text.replace_range(from..to, "");
            }
        }
        text.split_whitespace().any(|w| self.no.contains(&w))
    }

    /// Whether a text says that I will. "No lo haré" says that I will not.
    fn is_willing(&self, text: &str) -> bool {
        self.will.iter().any(|w| {
            let mut rest = text;
            while let Some((from, to)) = self.place(rest, w) {
                let mut before = rest[..from].split_whitespace().rev().take(2);
                if !before.any(|b| self.no.contains(&b)) {
                    return true;
                }
                rest = &rest[to..];
            }
            false
        })
    }

    /// Whether a text has nothing but small words and those of `more`.
    fn only(&self, text: &str, more: &[&[&str]]) -> bool {
        let known = || self.small.iter().chain(more.iter().copied().flatten());
        if self.spaced {
            let is = |k: &str, w: &str| k == w || self.without_accents(k).is_some_and(|k| k == w);
            let mut text = text.to_owned();
            for w in known().filter(|w| w.contains(' ')) {
                while let Some((from, to)) = self.place(&text, w) {
                    text.replace_range(from..to, "");
                }
            }
            return text
                .split_whitespace()
                .all(|w| w.bytes().all(|b| b.is_ascii_digit()) || known().any(|k| is(k, w)));
        }
        let mut text: String = text.chars().filter(|c| c.is_alphabetic()).collect();
        // Longer ones first, because shorter ones are parts of them.
        let mut all: Vec<&str> = known().copied().collect();
        all.sort_by_key(|w| std::cmp::Reverse(w.len()));
        for w in all {
            text = text.replace(w, "");
        }
        text.is_empty()
    }
}

/// Without what belongs to "PR" itself, as in "PRs", "PR-е" and "ПРом".
fn without_ending(behind: &str) -> &str {
    let plural = behind.strip_prefix('s');
    if let Some(rest) = plural.filter(|r| !r.starts_with(char::is_alphanumeric)) {
        return rest;
    }
    let rest = behind.strip_prefix(['-', '\'', '’']).unwrap_or(behind);
    let cyrillic = |c: char| matches!(c, 'а'..='я' | 'ё');
    let end = rest.find(|c| !cyrillic(c)).unwrap_or(rest.len());
    if end == 0 || end > 8 {
        behind
    } else {
        &rest[end..]
    }
}

/// "#12" or a link right behind the phrase names one that is there. So does
/// "in another PR, here: https://...".
fn is_named(behind: &str) -> bool {
    let named = |s: &str| {
        let next = s.trim_start_matches([' ', ':', '：', '(', '（', '[', '№']);
        let number = next.strip_prefix('#').and_then(|n| n.chars().next());
        next.starts_with("http") || number.is_some_and(|c| c.is_ascii_digit())
    };
    let mut colons = behind.match_indices([':', '：']);
    let colon = colons
        .next()
        .filter(|(at, _)| behind[..*at].chars().count() <= NEAR);
    named(behind) || colon.is_some_and(|(at, _)| named(&behind[at..]))
}

/// Whether the words around a phrase say the opposite, or that it is done.
/// `asks` is for a sentence that ends with a question mark.
pub fn taken_back(tongues: Tongues, before: &str, phrase: &str, behind: &str, asks: bool) -> bool {
    if tongues == 0 {
        return false;
    }
    // "Separater PR-Kommentar" is no pull request.
    let mut next = behind.chars();
    if tongues == DE && next.next() == Some('-') && next.next().is_some_and(char::is_uppercase) {
        return true;
    }
    let phrase_small = phrase.to_lowercase();
    // "Separates issues" is what English code does.
    if tongues == DE && phrase_small.ends_with("s issue") && behind.starts_with('s') {
        return true;
    }
    let behind = without_ending(behind);
    if is_named(behind) {
        return true;
    }
    // "Not in this PR, I left it out" is not done.
    let never = NOT_DONE.split(", ").any(|w| phrase_small.starts_with(w));
    // What it says before the phrase, and behind it.
    let (mut done, mut should) = ([false; 2], [false; 2]);
    for t in each(tongues) {
        let c = t.clause(before, phrase, behind);
        let near: String = c.behind.chars().take(NEAR).collect();
        if t.spaced {
            let mut all = c.before.split_whitespace().rev().enumerate();
            let no = all.find(|(_, w)| !t.between.contains(w));
            // "No próximo PR" is "in the next PR" in Portuguese.
            let is_no = |(n, w): (usize, &str)| {
                t.no.contains(&w) && !(n == 0 && w == "no" && tongues & PT != 0)
            };
            if no.is_some_and(is_no) && !asks || t.starts(&c.behind, t.no_behind) {
                return true;
            }
            done[0] |= t.has(&c.before, t.done);
            // "I added it, in a separate PR."
            if t.only(&c.before, &[]) && t.only(&c.behind, &[]) {
                let last = t.read(clause_before(before));
                done[0] |= t.has(&last, t.done);
                should[0] |= t.has(&last, t.should);
            }
            let comma = behind.starts_with(',') && !t.habit.is_empty();
            if comma && t.habit.contains(&c.before.trim()) {
                return true;
            }
        } else {
            let last = c.before.chars().rev().take(NEAR).collect::<Vec<_>>();
            let last: String = last.into_iter().rev().collect();
            // "要不要" asks.
            let asks = asks
                || ["要不要", "用不用", "需不需要"]
                    .iter()
                    .any(|w| last.contains(w));
            if t.has(&last, t.no) && !asks || t.has(&near, t.no_behind) {
                return true;
            }
            done[0] |= last.chars().rev().take(ALREADY).any(|c| c == '已');
        }
        done[1] |= t.has(&c.behind, t.done);
        should[0] |= t.has(&c.before, t.should);
        should[1] |= t.has(&c.behind, t.should);
        if t.starts(&c.behind, t.about) {
            return true;
        }
    }
    let done = done[0] && !should[0] || done[1] && !(should[0] || should[1]);
    done && !never && !asks
}

/// Whether the sentence says that I will do it there, or with `Agreed`, asks
/// whether I may.
pub fn promised(
    tongues: Tongues,
    voice: Voice,
    before: &str,
    phrase: &str,
    behind: &str,
    asks: bool,
) -> bool {
    let behind = without_ending(behind);
    each(tongues).any(|t| {
        let c = t.clause(before, phrase, behind);
        let all = t.read(&format!("{before}{phrase}{behind}"));
        let offer = t.has(&all, t.offer);
        if voice == Voice::Agreed && (asks || offer || t.has(&c.whole, t.may)) {
            return !t.has(&all, t.or);
        }
        if asks || offer || tongues != KO && t.has(&c.whole, t.not_i) {
            return false;
        }
        let says = |text: &str| t.is_willing(text) && !t.has(text, t.may);
        if tongues == KO {
            // What stands behind the verb is about something else.
            let ends = t.will.iter().filter_map(|w| t.place(&c.behind, w));
            let end = ends.map(|p| p.1).min();
            return match end {
                Some(end) => !t.has(&c.behind[..end], t.not_i),
                // "(or a later PR) with the same container" goes on.
                None => t.only(&c.behind, &[]) && !t.has(&c.before, t.or) && !goes_on(behind),
            };
        }
        // What may be behind "I'll do that in another PR" is about something else.
        if says(&c.whole) || says(&c.before) {
            return true;
        }
        if c.before.split_whitespace().any(|w| t.no.contains(&w)) {
            return false;
        }
        // "I'll do that, in a separate PR", and "in a separate PR" alone.
        if !t.only(&c.before, &[]) || !t.only(&c.behind, &[]) || t.has(&c.whole, t.may) {
            return false;
        }
        let last = t.read(clause_before(before));
        last.trim().is_empty() || says(&last) && !t.has(&last, t.not_i) || t.only(&last, &[t.yes])
    })
}

/// Whether an answer to my question says yes, with no "but".
pub fn is_yes(answer: &str) -> bool {
    let end = answer.trim_end().ends_with(['?', '？']);
    !end && ALL.iter().any(|t| {
        let first = t.read(&answer[..first_line(answer)]);
        if !t.has(&first, t.yes) || !t.only(&first, &[t.yes]) {
            return false;
        }
        // "No" is a small word of Portuguese, but it never starts a yes.
        let no = t.denies(&first) || first.split_whitespace().any(|w| w == "no");
        !no && !t.has(&t.read(answer), t.but)
    })
}

/// The first sentence, in which commas stand for nothing.
fn first_line(text: &str) -> usize {
    let text_end = text.len();
    let mut all = text.char_indices().peekable();
    while let Some((i, c)) = all.next() {
        let next = all.peek().is_none_or(|(_, n)| n.is_whitespace());
        if i > 0 && ("。！？\n".contains(c) || ".!?".contains(c) && next) {
            return i;
        }
    }
    text_end
}

/// Whether a text only agrees, without the phrases in it, which are blanked.
/// With `promise`, "I'll do that" agrees as well.
pub fn only_agrees(tongues: Tongues, text: &str, promise: bool) -> bool {
    each(tongues).any(|t| {
        let text = t.read(text);
        let will = if promise { t.will } else { &[] };
        t.only(&text, &[t.yes, t.all, will]) && !t.denies(&text)
    })
}

/// Whether a text has one of the words that `which` picks.
pub fn has(tongues: Tongues, text: &str, which: fn(&Tongue) -> &[&'static str]) -> bool {
    each(tongues).any(|t| t.has(&t.read(text), which(t)))
}

/// Whether a line begins with a word for all of the list above it.
pub fn begins_with_all(line: &str) -> bool {
    let first = &line[..first_end(line)];
    ALL.iter()
        .filter(|t| t.spaced)
        .any(|t| t.starts(&t.read(first), t.all))
}

pub fn but(t: &Tongue) -> &[&'static str] {
    t.but
}

#[cfg(test)]
mod tests {
    use super::{ALREADY, FAR, NEAR};
    use crate::config::Rules;
    use crate::later::{Phrases, find, only_agrees};
    use crate::promise::{Voice, is_yes};
    use std::sync::LazyLock;

    static KNOWN: LazyLock<Phrases> =
        LazyLock::new(|| Phrases::new(&Rules::default().followup_phrases));

    fn found(voice: Voice, all: &[&str], want: usize) {
        for s in all {
            assert_eq!(find(s, &KNOWN, voice).len(), want, "{voice:?} {s}");
        }
    }

    #[test]
    fn a_request_for_another_pull_request_is_found() {
        found(
            Voice::Theirs,
            &[
                "이 부분은 별도 PR로 분리해 주세요.",
                "후속 PR에서 정리해도 좋을 것 같아요",
                "이슈로 만들어 두면 좋겠습니다.",
                "이건 이번 PR 범위 밖이네요",
                "这个可以另开 PR 处理",
                "缓存部分建议在后续 PR 中优化。",
                "先这样，后续再优化",
                "不在这个 PR 里改了",
                "Pode ser em outro PR.",
                "Melhor abrir uma issue para isso",
                "Isso está fora do escopo deste PR",
                "Mejor en un PR aparte",
                "¿Puedes abrir un issue para esto?",
                "Podemos ver esto más adelante",
                "On peut faire ça dans une autre PR",
                "Tu peux ouvrir une issue pour le cache ?",
                "À traiter dans une PR séparée.",
                "Das gehört in einen separaten PR",
                "Können wir im nächsten PR machen",
                "Kannst du dafür ein neues Issue anlegen?",
                "Лучше вынести в отдельный PR",
                "Это можно сделать в следующем ПР",
                "Давай заведем отдельную задачу",
            ],
            1,
        );
    }

    #[test]
    fn what_is_done_or_not_wanted_is_none() {
        found(
            Voice::Theirs,
            &[
                "별도 PR로 분리했습니다.",
                "별도 PR은 필요 없습니다",
                "후속 PR #12 참고해 주세요",
                "不需要另开 PR",
                "这个已经在另一个 PR 改了",
                "在另一个 PR 里提到的问题",
                "在另一个 PR 中修改：https://github.com/o/r/pull/7",
                "下次先开个 issue 讨论",
                "Não precisa abrir uma issue",
                "Já foi corrigido em outro PR",
                "Isso foi feito no próximo PR: #12",
                "Não criar outro PR separado",
                "No hace falta un PR aparte",
                "Ya está arreglado en otro PR",
                "Gracias por el PR separado",
                "Pas besoin d'une autre PR",
                "C'est déjà corrigé dans une autre PR",
                "J'ai ajouté les tests, dans une PR dédiée.",
                "Merci pour la PR séparée",
                "Dafür braucht es keinen separaten PR",
                "Ist schon in einem anderen PR gefixt",
                "Siehe separaten PR-Kommentar",
                "The code separates issues by owner.",
                "Отдельный PR не нужен",
                "Уже исправлено в другом PR",
            ],
            0,
        );
    }

    /// A "no" or a "done" about something else takes nothing back.
    #[test]
    fn only_a_no_to_the_phrase_counts() {
        found(
            Voice::Theirs,
            &[
                "¿Por qué no lo dejas para otro PR?",
                "No me gusta mucho, mejor en otro PR",
                "No es urgente, puede ir en otro PR",
                "Não precisa ser agora, pode ser em outro PR",
                "Por que não fazer isso em outro PR?",
                "Ce n'est pas bloquant, à faire dans une autre PR",
                "Pourquoi pas dans une autre PR ?",
                "Nicht blockierend, kann in einem separaten PR kommen",
                "Warum nicht in einem separaten PR?",
                "Не критично, можно в отдельном PR",
                "Может, в отдельном PR?",
                "급하지 않으니 다음 PR에서 해주세요",
                "이건 별도 PR이 낫지 않을까요?",
                "不着急，可以放到下个 PR",
                "要不要另开 PR？",
                "不影响合并，后续再优化吧",
                "Esto ya funciona, pero los tests pueden ir en otro PR",
                "Já está bom, mas abre outro PR para os testes",
                "C'est déjà bien, mais fais le reste dans une autre PR",
                "Ist schon gut so, den Rest bitte im nächsten PR",
                "Уже хорошо, остальное в следующем PR",
                "이미 충분합니다. 나머지는 다음 PR에서 부탁드려요",
                "已经很好了，剩下的下个 PR 再说",
            ],
            1,
        );
        found(
            Voice::Theirs,
            &[
                "Prefiero que no lo hagas en otro PR",
                "No lo dejes para otro PR, arréglalo aquí",
                "Não deixa isso para outro PR",
                "Ne le fais pas dans une autre PR, corrige ici",
                "Je ne veux pas de PR séparée",
                "Bitte nicht in einem separaten PR, sondern hier",
                "Das muss nicht in einen eigenen PR",
                "Не надо выносить в отдельный PR",
                "Не делай это в отдельном PR",
                "별도 PR로 빼지 말고 여기서 고쳐주세요",
                "다음 PR로 미루지 마세요",
                "不要放到下个 PR，现在就改",
                "没必要单独开 PR",
            ],
            0,
        );
    }

    #[test]
    fn what_looks_like_a_no_or_a_done_is_none() {
        found(
            Voice::Theirs,
            &[
                // "No" is "in the" in Portuguese.
                "Melhor no próximo PR",
                "这里不需要,那就另开 PR 处理",
                // German for "was", and a file everywhere else.
                "El war en un PR aparte",
                "Das könnte in einem separaten PR behoben sein",
                "In einem separaten PR behoben werden",
                "Isso já foi feito em outro PR?",
            ],
            1,
        );
        found(
            Voice::Theirs,
            &[
                "Para o próximo PR, use o modelo",
                "Отдельным PR-ом #12",
                "Lo movi en otro PR",
                "Полуотдельный PR",
            ],
            0,
        );
    }

    #[test]
    fn my_own_promise_is_found() {
        found(
            Voice::Mine,
            &[
                "별도 PR로 진행하겠습니다.",
                "다음 PR에서 수정할게요",
                "我会另开 PR 处理",
                "后续再优化",
                "Vou fazer isso em outro PR",
                "Abro uma issue para isso.",
                "Renomearei isso em outro PR",
                "Lo haré en un PR aparte",
                "Voy a abrir un issue",
                "Renombraré esto en un PR aparte",
                "Je le ferai dans une autre PR",
                "Je vais ouvrir une issue, le cache peut attendre",
                "Ich mache das in einem separaten PR",
                "Kommt im nächsten PR",
                "Сделаю в отдельном PR",
                "Заведу задачу",
            ],
            1,
        );
    }

    #[test]
    fn what_i_ask_or_tell_is_no_promise() {
        found(
            Voice::Mine,
            &[
                "별도 PR로 분리해 주세요.",
                "별도 PR로 할까요?",
                "你可以另开 PR 吗？",
                "Você pode abrir outro PR?",
                "¿Lo hago en otro PR?",
                "Tu peux le faire dans une autre PR",
                "Soll ich das in einem separaten PR machen?",
                "Сделай в отдельном PR, пожалуйста",
                "Сделал в отдельном PR",
            ],
            0,
        );
        found(
            Voice::Agreed,
            &[
                "별도 PR로 할까요?",
                "可以另开 PR 处理吗？",
                "Posso fazer isso em outro PR?",
                "¿Lo hago en otro PR?",
                "Je peux le faire dans une autre PR ?",
                "Soll ich das in einem separaten PR machen?",
                "Можно сделать в отдельном PR?",
            ],
            1,
        );
        // A yes does not say which of the two.
        found(
            Voice::Agreed,
            &[
                "Faço aqui ou em outro PR?",
                "¿Lo hago aquí o en otro PR?",
                "Je le fais ici ou dans une autre PR ?",
                "Soll ich das hier machen oder in einem separaten PR?",
                "Сделать здесь или в отдельном PR?",
            ],
            0,
        );
    }

    #[test]
    fn a_plain_yes_is_known() {
        for s in [
            "네, 좋습니다!",
            "可以的，谢谢",
            "Sim, pode ser",
            "Claro!",
            "Sí, me parece bien",
            "Dale",
            "Oui, ça marche",
            "D'accord, merci !",
            "Ja, gerne",
            "Klar, danke!",
            "Да, давай",
            "Хорошо, спасибо",
            // These have a "no" of their own.
            "Sin problema",
            "Sem problema, ok",
            "Pas de problème, merci",
            "Не против",
        ] {
            assert!(is_yes(s), "{s}");
        }
        for s in [
            "아니요, 이번 PR에서 해주세요",
            "不行，这里改",
            "Não, melhor aqui",
            "Sim, mas faz aqui",
            "No, mejor aquí",
            "Sí, pero en este PR",
            "Sí. Pero en este PR",
            "Non, plutôt ici",
            "Oui mais dans cette PR",
            "Nein, bitte hier",
            "Ja, aber lieber hier",
            "Нет, лучше здесь",
            "Да, но в этом PR",
            "Oui ?",
            "Claro que no",
            "Claro que não",
            "Bien sûr que non",
            "Sicher nicht",
            "Да нет",
            "네트워크",
            // Of small words and a yes, but each says no.
            "No, claro",
            "No, tranquilo",
            "Não, ok",
            "No, boa ideia",
            "Pas d'accord",
            "Pas très bonne idée",
            "Не хорошо",
            "Не согласен",
            // "Ok" is a yes in most languages.
            "Ok. But do it here",
            "OK。でもここで",
        ] {
            assert!(!is_yes(s), "{s}");
        }
    }

    /// My own comments also explain the change.
    #[test]
    fn what_i_tell_about_it_is_no_promise() {
        found(
            Voice::Mine,
            &[
                "El siguiente PR usa esto",
                "Der nächste Schritt braucht einen eigenen PR",
            ],
            0,
        );
    }

    #[test]
    fn what_i_will_not_do_is_no_promise() {
        found(
            Voice::Mine,
            &[
                "No lo haré en otro PR",
                "No voy a abrir un issue",
                "Nunca lo haré en otro PR",
                "Jamás lo haré en otro PR",
                "Nunca farei isso em outro PR",
                "Je ne vais rien faire dans une autre PR",
                "我不打算另开 PR",
                "我不准备另开 PR 处理",
                "别的同事会另开 PR 修复",
                "별도 PR로 안 하겠습니다",
                "별도 PR은 만들지 않겠습니다",
                "Não vou abrir uma issue",
                "Não farei isso em outro PR",
                "Je ne le ferai pas dans une autre PR",
                "Ich mache das nicht in einem separaten PR",
                "Не буду делать в отдельном PR",
                "Не сделаю в отдельном PR",
                "다음 PR에서는 안 할게요",
                "我不会另开 PR",
                "Ele vai fazer isso em outro PR",
            ],
            0,
        );
        found(
            Voice::Mine,
            &[
                "No, lo haré en otro PR",
                "No hay problema lo haré en otro PR",
                "No lo haré aquí lo haré en otro PR",
                "Vou fazer no próximo PR que ele já está grande",
                "No lo haré aquí, lo haré en otro PR",
                "Não, vou fazer em outro PR",
                "Нет, сделаю в отдельном PR",
                "Не здесь, сделаю в отдельном PR",
                "아니요, 다음 PR에서 할게요",
            ],
            1,
        );
    }

    #[test]
    fn a_list_next_to_it_is_meant() {
        for (s, want) in [
            ("En otro PR:\n- nombres\n- tests", 2),
            ("В следующем PR:\n- имена\n- тесты", 2),
            ("Dans une autre PR :\n- les noms\n- les tests", 2),
            ("In einem separaten PR:\n- Namen\n- Tests\n- Doku", 3),
            ("후속 작업\n\n- 이름", 0),
            ("### 후속 작업\n\n- 이름\n- 테스트", 2),
            ("### Für später\n\n- Keine", 0),
            ("- nomes\n- testes\n\nTodos podem ficar para outro PR.", 2),
            ("- nomes\n- testes\nTodos podem ficar para outro PR.", 2),
            // These lists are about what belongs here.
            ("En otro PR todo menos esto:\n- nombres\n- tests", 1),
            ("Los nombres en otro PR, pero aquí:\n- tests\n- docs", 1),
        ] {
            assert_eq!(find(s, &KNOWN, Voice::Theirs).len(), want, "{s}");
        }
    }

    #[test]
    fn letters_are_read_as_people_type_them() {
        found(
            Voice::Theirs,
            &[
                "Proximo PR",
                "PRÓXIMO PR",
                "Pro\u{301}ximo PR",
                "Lass uns das im nächsten\nPR machen",
                "Сделай в отдельном\nPR",
                "отдельным PR-ом",
                "отдельным ПРом",
                "une autre ＰＲ",
            ],
            1,
        );
        found(
            Voice::Theirs,
            &[
                "Nao precisa de outro PR separado",
                "Na\u{303}o precisa de um PR separado",
            ],
            0,
        );
    }

    #[test]
    fn a_word_counts_up_to_its_distance() {
        let found = |s: String| find(&s, &KNOWN, Voice::Theirs).len();
        let x = |n| "好".repeat(n);
        for (n, want) in [(ALREADY - 1, 0), (ALREADY, 1)] {
            assert_eq!(found(format!("已{}另开 PR", x(n))), want, "{n}");
        }
        for (n, want) in [(NEAR - 3, 0), (NEAR - 2, 1)] {
            assert_eq!(found(format!("不需要{}另开 PR", x(n))), want, "{n}");
        }
        for (n, want) in [(NEAR, 0), (NEAR + 1, 1)] {
            let s = format!("在另一个 PR{}：https://example.com/1", x(n));
            assert_eq!(found(s), want, "{n}");
        }
        let words = (FAR - "hecho ".len()) / 2;
        for (n, want) in [(words, 0), (words + 1, 1)] {
            let s = format!("hecho {}en otro PR", "x ".repeat(n));
            assert_eq!(found(s), want, "{n}");
        }
    }

    /// The other languages must not take away what English says.
    #[test]
    fn an_english_phrase_keeps_its_meaning() {
        found(
            Voice::Theirs,
            &["No, a separate PR please", "Une separate PR"],
            1,
        );
        found(
            Voice::Theirs,
            &[
                "Сделал в separate PR",
                "这里不需要 separate PR",
                "No extra PR needed",
            ],
            0,
        );
        assert!(!only_agrees("Nicht", &KNOWN));
    }

    #[test]
    fn a_no_does_not_agree() {
        for (s, want) in [
            ("Sí, en otro PR", true),
            ("No próximo PR", true),
            ("Sí, en otro PR, separaten PR", true),
            ("Pas de problème, dans une autre PR", true),
            ("Не против, в отдельном PR", true),
            ("Pas d'accord, dans une autre PR", false),
            ("Не согласен, в отдельном PR", false),
            ("No, separate PR", false),
            ("Oui", false),
        ] {
            assert_eq!(only_agrees(s, &KNOWN), want, "{s}");
        }
        // Words of other languages change no English answer.
        for s in ["No, ok", "ok, no"] {
            assert!(!is_yes(s), "{s}");
        }
    }
}
