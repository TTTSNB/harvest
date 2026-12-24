// Which pane answers which question. A code with no pane of its own is shown as what it is, and
// can be put off.
import { Accounts, OwnReturn } from './Accounts';
import { AppName, Route, WhichSource } from './Belong';
import { Unbuilt } from './Pane';
import { Single } from './Single';
import type { Props } from './useAnswer';

export function Answer(props: Props) {
  const { row, tools } = props;
  switch (row.code) {
    case 'whose_account':
      return <Accounts {...props} />;
    case 'own_return':
      return <OwnReturn {...props} />;
    case 'which_source':
      return <WhichSource {...props} />;
    case 'app_name':
      return <AppName {...props} />;
    case 'route':
      return <Route {...props} />;
    case 'payee':
    case 'no_name':
    case 'rules_differ':
    case 'waiting_paper':
    case 'no_paper':
    case 'file_question':
    case 'waiting_answer':
      return <Single {...props} />;
    default:
      return <Unbuilt row={row} tools={tools} />;
  }
}
